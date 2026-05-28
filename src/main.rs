#![no_std]
#![no_main]

use rp2040_boot2;
use cortex_m_rt::entry;
use panic_halt as _;

slint::include_modules!();

#[link_section = ".boot2"]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

#[entry]
fn main() -> ! {
    let ui = MainWindow::new().unwrap();
    ui.run().unwrap();
    loop {}
}