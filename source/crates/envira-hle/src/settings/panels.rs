//! Panel-only F10 settings on the old Envira overlay: the original
//! `panel_scale` is applied; the 0.8/0.9 extra panel props (position, menu
//! scale, opacity, key rebind) belong to the new overlay UI and stay out.
use super::Setting;

pub(super) const EXTRA: &[Setting] = &[];

pub(super) fn apply(def: &Setting, value: Option<f64>) {
    let v = value.unwrap_or(1.0);
    match def.key {
        "panel_scale" => envira_gpu::overlay::ask_panel_scale((v * 100.0).round() as u32),
        "perf_overlay" => envira_gpu::overlay::perf::set_size(envira_gpu::overlay::perf::Size::of(v as u32)),
        "menu_key" => crate::modules::gameinput::set_menu_key(v as u8),
        "first_person_key" => crate::modules::gameinput::set_first_person_key(v as u8),
        "panel_key" => crate::modules::gameinput::set_perf_key(v as u8),
        _ => {}
    }
}
