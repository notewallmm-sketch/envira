//! Crash helper: keeps the title running through simple null-pointer faults
//! and stops it with a clear crash code if it starts swallowing RAM.
//!
//! Recovery is deliberately narrow: only data faults (read/write) on the low
//! null page while the instruction pointer is inside the mapped title image.
//! The faulting instruction is decoded with iced-x86 and, for a plain
//! `mov`/`movzx`/`movsx`/`movsxd` load from memory into a 32/64-bit GPR, that
//! register is zeroed (the value the load would have produced from the null
//! page) and the instruction is skipped. A plain store to the null page is
//! skipped without touching registers. Anything else (arithmetic with memory,
//! compares, string moves, segment/FS/GS or RIP-relative operands, 8/16-bit
//! destinations, loads into RSP) is left to the ordinary crash report. The
//! budgets are atomic so two threads faulting at once cannot overrun them.
//!
//! Formatting and logging from the exception handler use a stack buffer and a
//! pre-opened log file (try-lock, no allocation) because the faulting thread
//! may hold the heap or stderr lock.
//!
//! The memory watchdog samples private commit and working set once a second.
//! When the process stays above the limit (the lower of 92% of physical RAM
//! and physical RAM minus 1.5 GiB) for four seconds in a row, it writes a
//! crash record and exits with `MEMORY_PRESSURE_CODE`.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};
use windows_sys::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{
    CONTEXT, EXCEPTION_RECORD, ReadProcessMemory, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX,
    SEM_NOOPENFILEERRORBOX, SetErrorMode,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{ExitProcess, GetCurrentProcess};

/// Exit code written when the memory watchdog stops the title.
pub const MEMORY_PRESSURE_CODE: u32 = 0xE000_0001;

/// Faults below this address are null-pointer accesses.
const NULL_PAGE_LIMIT: u64 = 0x1_0000;
/// Most faults recovered in one process.
const MAX_RECOVERIES: u32 = 32;
/// Most times the same instruction may fault and be skipped.
const MAX_SAME_INSTRUCTION: u32 = 4;
/// Seconds the process must stay above the memory limit before it is stopped.
const MEMORY_GRACE_SECONDS: u32 = 4;
/// Smallest explicit watchdog limit accepted from `ENVIRA_MEM_WATCHDOG_MB`, in MB.
const MIN_WATCHDOG_LIMIT_MB: u64 = 1024;
/// Physical memory left to Windows and everything else by the default limit, in MB.
const RESERVED_PHYSICAL_MB: u64 = 1536;
/// Recent faulting-instruction slots for the per-instruction budget.
const RECENT_SLOTS: usize = 8;

static TITLE_BASE: AtomicUsize = AtomicUsize::new(0);
static TITLE_END: AtomicUsize = AtomicUsize::new(0);
static RECOVERIES: AtomicU32 = AtomicU32::new(0);
/// Per-slot `(rip << 4) | hits`; updated with a compare-exchange so two threads
/// faulting at the same or different instructions never lose a hit.
static RECENT: [AtomicU64; RECENT_SLOTS] = [const { AtomicU64::new(0) }; RECENT_SLOTS];

/// Enables null-fault recovery for the mapped title image
/// `base .. base + size`. Call once before running title code. Also turns
/// off the system's error/crash dialogs so a fault is handled by this helper
/// (and reported to `crashes.log`) instead of a WER box covering the window.
pub fn enable_crash_helper(base: usize, size: usize) {
    TITLE_BASE.store(base, Ordering::Release);
    TITLE_END.store(base.saturating_add(size), Ordering::Release);
    // SAFETY: a plain process-wide mode change; the previous mode is ignored.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    }
}

/// The title's entity damage function (`title+0x2b831e0`): `rbx` holds the
/// entity a lookup returned. The lookup's second attempt is not null-checked
/// at `title+0x2b8368d`, so a missing entity reaches `mov r14,[rbx+0x520]`
/// at `title+0x2b83478` with `rbx = 0`. The caller is the trainer's co-op
/// damage sync (`dxgi.dll+0x38e3af`). When `rbx` is zero anywhere after the
/// lookup has stored it (`0x2b83208` on), the entity is missing: return
/// early through the function's own epilogue with `rax = 0` (the not-found
/// answer) instead of letting it read the null entity.
const DAMAGE_FN_LOOKUP_DONE: usize = 0x2b83208;
const DAMAGE_FN_END: usize = 0x2b83635;
const DAMAGE_FN_EPILOGUE: usize = 0x2b83635;

/// A fault at a known title-code site. Returns the resume RVA and a label
/// when `context` at `rva` (relative to the image base) is one of them.
fn known_null_fault(rva: usize, context: &mut CONTEXT) -> Option<(usize, &'static str)> {
    if (DAMAGE_FN_LOOKUP_DONE..DAMAGE_FN_END).contains(&rva) && context.Rbx == 0 {
        context.Rax = 0;
        return Some((DAMAGE_FN_EPILOGUE, "null entity in the title's entity damage call"));
    }
    None
}

/// What skipping a confirmed plain instruction does to the saved context.
enum Skip {
    /// A load from the null page into this 64-bit register: zero it.
    Load(Register),
    /// A store to the null page: discard the write, registers unchanged.
    Store,
}

struct Faulting {
    len: usize,
    skip: Skip,
}

/// Decodes the faulting instruction at `rip`. Up to 15 bytes are read starting
/// at `rip`, across a page boundary if needed but never past `end` (the end of
/// the title image, which the CPU fetched the instruction from). Only plain
/// `mov`/`movzx`/`movsx`/`movsxd` instructions with one memory operand are
/// accepted; see the module docs.
fn decode_faulting(rip: usize, write: bool, end: usize) -> Option<Faulting> {
    let available = end.saturating_sub(rip).min(15);
    if available == 0 {
        return None;
    }
    let mut bytes = [0u8; 15];
    let mut copied = 0;
    // SAFETY: the OS checks the source range; destination is a live array.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            rip as *const _,
            bytes.as_mut_ptr().cast(),
            available,
            &mut copied,
        )
    };
    if ok == 0 || copied < 1 || copied > available {
        return None;
    }
    let mut decoder = Decoder::with_ip(64, &bytes[..copied], rip as u64, DecoderOptions::NONE);
    let mut instruction = Instruction::default();
    decoder.decode_out(&mut instruction);
    let len = instruction.len();
    if len == 0 || len > copied || instruction.is_invalid() {
        return None;
    }
    if !matches!(
        instruction.mnemonic(),
        Mnemonic::Mov | Mnemonic::Movzx | Mnemonic::Movsx | Mnemonic::Movsxd
    ) {
        return None;
    }
    if instruction.op_count() != 2 {
        return None;
    }
    if instruction.has_lock_prefix()
        || instruction.has_rep_prefix()
        || instruction.has_repne_prefix()
    {
        return None;
    }
    // FS/GS memory operands add the TEB/TLS base: not a null-page access.
    // RIP-relative operands point into the image, never into the null page.
    if instruction.has_segment_prefix()
        || matches!(instruction.memory_segment(), Register::FS | Register::GS)
        || instruction.is_ip_rel_memory_operand()
    {
        return None;
    }
    if write {
        // `mov [mem], reg|imm`: discard the store. op0 is the memory destination.
        if instruction.op0_kind() != OpKind::Memory {
            return None;
        }
        if !matches!(
            instruction.op1_kind(),
            OpKind::Register
                | OpKind::Immediate8
                | OpKind::Immediate16
                | OpKind::Immediate32
                | OpKind::Immediate64
                | OpKind::Immediate8to16
                | OpKind::Immediate8to32
                | OpKind::Immediate8to64
                | OpKind::Immediate32to64
        ) {
            return None;
        }
        Some(Faulting { len, skip: Skip::Store })
    } else {
        // `mov reg, [mem]` / `movzx` / `movsx` / `movsxd`: op0 is a GPR, op1 memory.
        if instruction.op0_kind() != OpKind::Register || instruction.op1_kind() != OpKind::Memory {
            return None;
        }
        let destination = gpr64_destination(instruction.op0_register())?;
        // Resuming with RSP = 0 cannot work (the next push, pop, call or return
        // faults outside the null page), so a load into RSP is not recovered.
        // RBP is an ordinary general register in x64: clearing it is allowed
        // like any other GPR (frame-pointer code simply faults again, within
        // the bounded budget).
        if destination == Register::RSP {
            return None;
        }
        Some(Faulting { len, skip: Skip::Load(destination) })
    }
}

/// The 64-bit register a 32- or 64-bit GPR operand names. A 32-bit `mov`
/// zero-extends into the full 64-bit register, so zeroing the 64-bit register
/// is also correct for 32-bit destinations. 8/16-bit destinations would have
/// to preserve the upper bits and are rejected (`None`).
fn gpr64_destination(register: Register) -> Option<Register> {
    Some(match register {
        Register::RAX | Register::EAX => Register::RAX,
        Register::RCX | Register::ECX => Register::RCX,
        Register::RDX | Register::EDX => Register::RDX,
        Register::RBX | Register::EBX => Register::RBX,
        Register::RSP | Register::ESP => Register::RSP,
        Register::RBP | Register::EBP => Register::RBP,
        Register::RSI | Register::ESI => Register::RSI,
        Register::RDI | Register::EDI => Register::RDI,
        Register::R8 | Register::R8D => Register::R8,
        Register::R9 | Register::R9D => Register::R9,
        Register::R10 | Register::R10D => Register::R10,
        Register::R11 | Register::R11D => Register::R11,
        Register::R12 | Register::R12D => Register::R12,
        Register::R13 | Register::R13D => Register::R13,
        Register::R14 | Register::R14D => Register::R14,
        Register::R15 | Register::R15D => Register::R15,
        _ => return None,
    })
}

fn clear_register(context: &mut CONTEXT, register: Register) {
    let slot = match register {
        Register::RAX => &mut context.Rax,
        Register::RCX => &mut context.Rcx,
        Register::RDX => &mut context.Rdx,
        Register::RBX => &mut context.Rbx,
        Register::RSP => &mut context.Rsp,
        Register::RBP => &mut context.Rbp,
        Register::RSI => &mut context.Rsi,
        Register::RDI => &mut context.Rdi,
        Register::R8 => &mut context.R8,
        Register::R9 => &mut context.R9,
        Register::R10 => &mut context.R10,
        Register::R11 => &mut context.R11,
        Register::R12 => &mut context.R12,
        Register::R13 => &mut context.R13,
        Register::R14 => &mut context.R14,
        Register::R15 => &mut context.R15,
        _ => return,
    };
    *slot = 0;
}

/// Fixed-size stack buffer for formatting inside the exception handler, where
/// the heap allocator may be the thing that faulted.
struct StackBuf {
    bytes: [u8; 512],
    len: usize,
}

impl StackBuf {
    fn new() -> Self {
        Self { bytes: [0; 512], len: 0 }
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let source = s.as_bytes();
        let room = self.bytes.len() - self.len;
        let n = room.min(source.len());
        self.bytes[self.len..self.len + n].copy_from_slice(&source[..n]);
        self.len += n;
        Ok(())
    }
}

/// Called from the vectored exception handler on the faulting thread for
/// access violations. Returns `true` when the faulting instruction was skipped
/// and execution should continue.
pub(crate) fn recover(fault: &EXCEPTION_RECORD, context: &mut CONTEXT) -> bool {
    if fault.ExceptionCode != EXCEPTION_ACCESS_VIOLATION
        || fault.ExceptionFlags != 0
        || fault.NumberParameters < 2
    {
        return false;
    }
    let base = TITLE_BASE.load(Ordering::Acquire);
    let end = TITLE_END.load(Ordering::Acquire);
    if base == 0 || end <= base {
        return false;
    }
    let rip = context.Rip as usize;
    if rip < base || rip >= end || fault.ExceptionAddress as usize != rip {
        return false;
    }
    // Only data faults: 0 read, 1 write, 8 instruction fetch.
    let kind = fault.ExceptionInformation[0];
    if kind != 0 && kind != 1 {
        return false;
    }
    let address = fault.ExceptionInformation[1] as u64;
    if address >= NULL_PAGE_LIMIT {
        return false;
    }
    // Known title-code sites first: a missing entity is answered early
    // instead of stepping through the function one null read at a time.
    if let Some((resume_rva, what)) = known_null_fault(rip - base, context) {
        let Ok(previous) = RECOVERIES.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < MAX_RECOVERIES).then_some(n + 1)
        }) else {
            return false;
        };
        let total = previous + 1;
        let resume_rva = base + resume_rva;
        context.Rip = resume_rva as u64;
        let mut line = StackBuf::new();
        let _ = write!(
            &mut line,
            "envira: crash helper: {what} at title+{:#x} (address {address:#x}); returned early to title+{:#x} ({total}/{MAX_RECOVERIES})\n",
            rip - base,
            resume_rva - base
        );
        crate::crash::log_recovery(line.as_str());
        return true;
    }
    let Some(faulting) = decode_faulting(rip, kind == 1, end) else {
        return false;
    };
    if rip.checked_add(faulting.len).is_none_or(|next| next > end) {
        return false;
    }
    // Per-instruction budget. One atomic word per slot holds the RIP (bits
    // 4..63) and the hit count (bits 0..3); compare-exchange keeps concurrent
    // faults on the same instruction exact. User-mode RIPs fit in 60 bits.
    let rip_key = ((rip as u64) & 0x0FFF_FFFF_FFFF_FFF0) << 4;
    let slot = &RECENT[((rip >> 4) as usize) & (RECENT_SLOTS - 1)];
    let mut current = slot.load(Ordering::Acquire);
    loop {
        let hits = if (current & !0xF) == rip_key {
            (current & 0xF) as u32 + 1
        } else {
            1
        };
        if hits > MAX_SAME_INSTRUCTION {
            return false;
        }
        let next = rip_key | u64::from(hits);
        match slot.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => break,
            Err(seen) => current = seen,
        }
    }
    // Process-wide budget: reserve one recovery atomically so concurrent
    // faults on two threads cannot both pass the limit.
    let Ok(previous) = RECOVERIES.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
        (n < MAX_RECOVERIES).then_some(n + 1)
    }) else {
        return false;
    };
    let total = previous + 1;
    match faulting.skip {
        Skip::Load(register) => clear_register(context, register),
        Skip::Store => {}
    }
    context.Rip = (rip + faulting.len) as u64;
    let kind = if kind == 0 { "read" } else { "write" };
    let mut line = StackBuf::new();
    let _ = write!(
        &mut line,
        "envira: crash helper recovered a null {kind} at {address:#x} in title code; skipped {} bytes at title+{:#x} ({total}/{MAX_RECOVERIES})\n",
        faulting.len,
        rip - base
    );
    crate::crash::log_recovery(line.as_str());
    true
}

/// Asked to shed memory before the watchdog has to stop the title: called on
/// the watchdog thread once when memory has stayed above 85% of the limit for
/// [`SOFT_GRACE_SECONDS`] seconds. Set from the app with
/// [`on_soft_memory_pressure`].
static SOFT_HOOK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
/// Seconds the process must stay above the soft limit before the hook runs.
const SOFT_GRACE_SECONDS: u32 = 2;
/// Percent of the hard limit at which the soft stage begins.
const SOFT_PERCENT: u64 = 85;

/// Registers what to do at the soft memory stage (thin the card, drop
/// caches). One hook per process.
pub fn on_soft_memory_pressure(hook: fn()) {
    let _ = SOFT_HOOK.set(hook);
}

/// Starts the background memory watchdog. Set `ENVIRA_MEM_WATCHDOG=0` to turn
/// it off, or `ENVIRA_MEM_WATCHDOG_MB=<megabytes>` (at least 1024) to set an
/// explicit limit for private commit and for working set.
pub fn start_memory_watchdog() {
    if std::env::var("ENVIRA_MEM_WATCHDOG")
        .is_ok_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "none"))
    {
        return;
    }
    let explicit_limit_mb: Option<u64> = match std::env::var("ENVIRA_MEM_WATCHDOG_MB") {
        Ok(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                match trimmed.parse::<u64>() {
                    Ok(mb) if mb >= MIN_WATCHDOG_LIMIT_MB => Some(mb),
                    Ok(mb) => {
                        tracing::warn!(
                            mb,
                            min_mb = MIN_WATCHDOG_LIMIT_MB,
                            "crash helper: ENVIRA_MEM_WATCHDOG_MB is below the minimum; using {MIN_WATCHDOG_LIMIT_MB} MB"
                        );
                        Some(MIN_WATCHDOG_LIMIT_MB)
                    }
                    Err(_) => {
                        tracing::warn!(
                            value = %value,
                            "crash helper: ENVIRA_MEM_WATCHDOG_MB is not a whole number of MB; using the default limit"
                        );
                        None
                    }
                }
            }
        }
        Err(_) => None,
    };
    let spawned = std::thread::Builder::new()
        .name("envira-guard".into())
        .spawn(move || watchdog_loop(explicit_limit_mb));
    if let Err(error) = spawned {
        tracing::warn!(%error, "crash helper: memory watchdog did not start");
    }
}

fn watchdog_loop(explicit_limit_mb: Option<u64>) {
    let mut over_seconds = 0u32;
    let mut soft_seconds = 0u32;
    let mut soft_fired = false;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(sample) = sample_memory() else { continue };
        let limit_mb = explicit_limit_mb.unwrap_or_else(|| {
            (sample.total_phys_mb * 92 / 100).min(sample.total_phys_mb.saturating_sub(RESERVED_PHYSICAL_MB))
        });
        // Soft stage: before the hard stop, ask once for memory to be given
        // back (card level down, textures thinned) while there is still room.
        let soft_limit_mb = limit_mb * SOFT_PERCENT / 100;
        if sample.commit_mb > soft_limit_mb || sample.working_set_mb > soft_limit_mb {
            soft_seconds = soft_seconds.saturating_add(1);
            if soft_seconds >= SOFT_GRACE_SECONDS && !soft_fired {
                soft_fired = true;
                tracing::warn!(
                    commit_mb = sample.commit_mb,
                    working_set_mb = sample.working_set_mb,
                    soft_limit_mb,
                    limit_mb,
                    "crash helper: title memory above the soft limit; asking for memory relief"
                );
                if let Some(hook) = SOFT_HOOK.get() {
                    hook();
                }
            }
        } else {
            soft_seconds = 0;
            soft_fired = false;
        }
        if sample.commit_mb > limit_mb || sample.working_set_mb > limit_mb {
            over_seconds += 1;
            if over_seconds == 1 || over_seconds == MEMORY_GRACE_SECONDS {
                tracing::warn!(
                    commit_mb = sample.commit_mb,
                    working_set_mb = sample.working_set_mb,
                    total_phys_mb = sample.total_phys_mb,
                    limit_mb,
                    over_seconds,
                    "crash helper: title memory above limit"
                );
            }
            if over_seconds >= MEMORY_GRACE_SECONDS {
                stop_for_memory_pressure(&sample, limit_mb);
            }
        } else {
            over_seconds = 0;
        }
    }
}

struct MemorySample {
    total_phys_mb: u64,
    commit_mb: u64,
    working_set_mb: u64,
}

fn sample_memory() -> Option<MemorySample> {
    // SAFETY: the struct is plain data, its length field set by us.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    // SAFETY: the struct is plain data; Windows writes it up to `cb` bytes.
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) } == 0 {
        return None;
    }
    Some(MemorySample {
        total_phys_mb: status.ullTotalPhys / (1024 * 1024),
        commit_mb: counters.PagefileUsage as u64 / (1024 * 1024),
        working_set_mb: counters.WorkingSetSize as u64 / (1024 * 1024),
    })
}

/// Stops the whole process with `MEMORY_PRESSURE_CODE` from the watchdog
/// thread (`ExitProcess` ends every thread, not just this one), after the
/// crash record is appended to `crashes.log` and stderr.
fn stop_for_memory_pressure(sample: &MemorySample, limit_mb: u64) -> ! {
    // Keep the write self-contained: this runs while the title may be in a
    // bad allocator state, so format into a stack buffer first.
    let mut text = StackBuf::new();
    let _ = write!(
        &mut text,
        "envira: crash helper stopped the title for memory pressure after {MEMORY_GRACE_SECONDS}s above {limit_mb} MB\
         \nenvira: crash code 0x{MEMORY_PRESSURE_CODE:08X} (ENVIRA_MEMORY_PRESSURE)\
         \nenvira: working set {} MB, private commit {} MB, physical RAM {} MB",
        sample.working_set_mb, sample.commit_mb, sample.total_phys_mb
    );
    crate::crash::log_crash(text.as_str());
    let _ = std::io::Write::flush(&mut std::io::stderr());
    // Give the log file write a moment before the process disappears.
    std::thread::sleep(Duration::from_millis(250));
    // SAFETY: ends this process with the crash code above for the launcher/launch script.
    unsafe { ExitProcess(MEMORY_PRESSURE_CODE) }
}
