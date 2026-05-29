#![no_std]
#![no_main]

extern crate alloc;

use alloc::rc::Rc;
use embedded_hal::delay::DelayNs;
use cortex_m_rt::entry;
use panic_halt as _;
use embedded_alloc::LlffHeap as Heap;

use rp2040_hal as hal;
use hal::{
    clocks::{init_clocks_and_plls, Clock},
    pac,
    sio::Sio,
    watchdog::Watchdog,
    gpio::{FunctionSpi, Pins},
    fugit::RateExtU32,
    Timer,
};

use embedded_hal::digital::OutputPin;
use embedded_hal_bus::spi::ExclusiveDevice;
use mipidsi::{
    Builder,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    interface::SpiInterface,
};
use embedded_graphics_core::prelude::*;

use slint::platform::{
    Platform,
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
};

#[global_allocator]
static HEAP: Heap = Heap::empty();

slint::include_modules!();

#[unsafe(link_section = ".boot2")]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

const XTAL_FREQ_HZ: u32 = 12_000_000;
const WIDTH: usize = 240;

struct PicoPlatform {
    window: Rc<MinimalSoftwareWindow>,
    timer: Timer,
}

impl Platform for PicoPlatform {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> core::time::Duration {
        core::time::Duration::from_micros(self.timer.get_counter().ticks())
    }
}

#[entry]
fn main() -> ! {
    {
        use core::mem::MaybeUninit;
        const HEAP_SIZE: usize = 100 * 1024;
        static mut HEAP_MEM: [MaybeUninit<u8>; HEAP_SIZE] = [MaybeUninit::uninit(); HEAP_SIZE];
        unsafe { HEAP.init(core::ptr::addr_of_mut!(HEAP_MEM) as usize, HEAP_SIZE) }
    }

    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let sio = Sio::new(pac.SIO);

    let clocks = init_clocks_and_plls(
        XTAL_FREQ_HZ, pac.XOSC, pac.CLOCKS, pac.PLL_SYS, pac.PLL_USB,
        &mut pac.RESETS, &mut watchdog,
    ).ok().unwrap();

    let timer = Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);
    let mut delay = timer;

    let pins = Pins::new(pac.IO_BANK0, pac.PADS_BANK0, sio.gpio_bank0, &mut pac.RESETS);

    let spi_sclk = pins.gpio18.into_function::<FunctionSpi>();
    let spi_mosi = pins.gpio19.into_function::<FunctionSpi>();
    let cs = pins.gpio17.into_push_pull_output();
    let dc = pins.gpio16.into_push_pull_output();
    let mut bl = pins.gpio20.into_push_pull_output();
    bl.set_high().unwrap();
    let mut led = pins.gpio25.into_push_pull_output();

    let spi = hal::Spi::<_, _, _, 8>::new(pac.SPI0, (spi_mosi, spi_sclk));
    let spi = spi.init(
        &mut pac.RESETS,
        clocks.peripheral_clock.freq(),
        62_500_000u32.Hz(),
        embedded_hal::spi::MODE_3,
    );

    let spi_device = ExclusiveDevice::new_no_delay(spi, cs).unwrap();

    let mut buffer = [0u8; 512];
    let di = SpiInterface::new(spi_device, dc, &mut buffer);

    let mut display = Builder::new(ST7789, di)
        .display_size(135, 240)
        .display_offset(52, 40)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .init(&mut delay)
        .unwrap();

    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    window.set_size(slint::PhysicalSize::new(240, 135));

    slint::platform::set_platform(alloc::boxed::Box::new(PicoPlatform {
        window: window.clone(),
        timer,
    }))
    .unwrap();

    let _ui = MainWindow::new().unwrap();
    led.set_high().unwrap();

    let mut line_buffer = [Rgb565Pixel(0); WIDTH];

    loop {
        slint::platform::update_timers_and_animations();
        window.draw_if_needed(|renderer| {
            renderer.render_by_line(DisplayWrapper {
                display: &mut display,
                line_buffer: &mut line_buffer,
            });
        });
    }
}

struct DisplayWrapper<'a, D> {
    display: &'a mut D,
    line_buffer: &'a mut [Rgb565Pixel],
}

impl<'a, D: DrawTarget<Color = embedded_graphics_core::pixelcolor::Rgb565>>
    slint::platform::software_renderer::LineBufferProvider for DisplayWrapper<'a, D>
{
    type TargetPixel = Rgb565Pixel;

    fn process_line(
        &mut self,
        line: usize,
        range: core::ops::Range<usize>,
        render_fn: impl FnOnce(&mut [Self::TargetPixel]),
    ) {
        let buf = &mut self.line_buffer[range.clone()];
        render_fn(buf);

        let _ = self.display.fill_contiguous(
            &embedded_graphics_core::primitives::Rectangle::new(
                Point::new(range.start as i32, line as i32),
                Size::new(range.len() as u32, 1),
            ),
            buf.iter().map(|p| embedded_graphics_core::pixelcolor::Rgb565::from(
                embedded_graphics_core::pixelcolor::raw::RawU16::new(p.0)
            )),
        );
    }
}