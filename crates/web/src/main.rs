//! Mounts the page.

fn main() {
    console_error_panic_hook::set_once();
    zebra_web::log::init();
    leptos::mount::mount_to_body(zebra_web::app::App);
    zebra_web::prototype_clues::install();
}
