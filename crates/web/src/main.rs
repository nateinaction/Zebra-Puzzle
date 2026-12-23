//! Mounts the page.

fn main() {
    console_error_panic_hook::set_once();
    zebra_web::log::init();
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("boot-loading"))
    {
        el.remove();
    }
    leptos::mount::mount_to_body(zebra_web::app::App);
}
