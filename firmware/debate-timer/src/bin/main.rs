#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![allow(
    renamed_and_removed_lints,
    reason = "nightly clippy renamed `large_stack_frames` to `large_unopt_stack_frames`; the old name works on both"
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use embassy_time::{Duration, Ticker, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Input, Pull};
use esp_hal::timer::timg::TimerGroup;
use esp_hal::analog::adc::{Adc, Attenuation, AdcConfig};
use log::{error, info};
use heapless::String;
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    Builder
};
use embedded_graphics::{
    pixelcolor::Rgb565, 
    primitives::{Circle, Primitive, PrimitiveStyle, Triangle, Rectangle, RoundedRectangle}, 
    prelude::*
};


#[panic_handler]
fn panic(panic_info: &core::panic::PanicInfo) -> ! {
    error!("{}", panic_info);
    loop {}
}
// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 2.1.0
    // generator parameters: -o esp32c3 -o unstable-hal -o embassy -o log -o wokwi

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let p = esp_hal::init(config);
    let sw1 = Input::new(p.GPIO5, Pull::pull_up);
    let sw2 = Input::new(p.GPIO6, Pull::pull_up);
    let sw3 = Input::new(p.GPIO4, Pull::pull_up);
    let sw4 = Input::new(p.GPIO3, Pull::pull_up);
    // Logs on USB-Serial-JTAG. `esp_log::init_uart!` logs on UART0 instead.
    esp_log::init_usb!(p);

    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0);

    info!("Embassy initialized!");

    // TODO: Spawn some tasks
    let _ = spawner;

    loop {    
        Timer::after(Duration::from_secs(15 * 60)).await;
        Rtc::sleep_deep();
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/ tree/esp-hal-v1.3.0/examples
}
const PRIMARY: Rgb565 = Rgb565::new(0,0,0);

//mode wheel thingy
async fn mode () {
    //let modes: [&str; 6] = ["Clock", "Timer", "Stopwatch","Worlds", "PF", "LD"];
    let sw1 = Input::new(p.GPIO5, Pull::pull_up);
    let mut current_mode: usize= 0;
    loop {
        match current_mode % 6 {
            0 => time().await,
            1 => custom().await,
            2 => stopwatch().await,
            3 => worlds().await,
            4 => pf().await,
            5 => ld().await,
        }    
        sw1.wait_for_low().await;
        current_mode += 1;
        sw1.wait_for_high().await;
    }
}

fn worlds () {

}

//standardized format
struct Speech {
    name: String<{usize}>,
    minutes: usize,
    seconds: usize,
} 

impl Speech {
    fn render () {
        
    }
    async fn time_logic (&self) {
    let sw2 = Input::new(p.GPIO6, Pull::pull_up);
    let mut minutes: usize = 0;
    let mut seconds: usize = 0;
    loop {
        sw2.wait_for_low().await;
        timer(minutes, seconds);
        sw2.wait_for_high().await;
    }
    }
}

//its so over
use embassy_sync::signal::Signal;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
async fn timer (minutes: usize, seconds: usize) {
    let mut remaining_minutes: Signal<CriticalSectionRawMutex, u64> = Signal::from(minutes);
    let mut remaining_seconds: Signal<CriticalSectionRawMutex, u64> = Signal::from(seconds);
    let mut remaining_total: u64 = (remaining_minutes*60) + remaining_seconds;
    loop {
        sw3.wait_for_low().await;
        minutes += 1;
        sw3.wait_for_high().await;
        sw4.wait_for_low().await;
        seconds += 1;
        sw4.wait_for_high().await;
    }
    while remaining_total > 0 {
        Ticker::every(Duration::from_secs(1)).await;
        remaining_seconds -= 1;
        if remaining_seconds == 0 {
            remaining_minutes -=1;
        }
        remaining_minutes.signal(self);
        remaining_seconds.signal(self);
    }
}

//lots more polish to come


async fn battery_read() {
    loop {
    let mut adc1_config = AdcConfig::new();
    let mut pin = adc1_config.enable_pin(p.GPIO2, Attenuation::_11dB);
    let mut adc1 = Adc::new(p.ADC1, adc1_config)?;

    loop {
        let pin_value = nb::block!(adc1.read_oneshot(&mut pin))?;
        Timer::after(Duration::from_secs(10 * 60)).await;
        }
    }
}

//Initialize display boilerplate from github
    let io = Io::new(peripherals.GPIO, peripherals.IO_MUX);

    // Disable the RTC and TIMG watchdog timers
    let mut rtc = Rtc::new(peripherals.LPWR);
    let timer_group0 = TimerGroup::new(peripherals.TIMG0);
    let mut wdt0 = timer_group0.wdt;
    let timer_group1 = TimerGroup::new(peripherals.TIMG1);
    let mut wdt1 = timer_group1.wdt;
    rtc.swd.disable();
    rtc.rwdt.disable();
    wdt0.disable();
    wdt1.disable();

    // Define the delay struct, needed for the display driver
    let mut delay = Delay::new();

    // Define the Data/Command select pin as a digital output
    let dc = Output::new(io.pins.gpio7, Level::Low);
    // Define the reset pin as digital outputs and make it high
    let mut rst = Output::new(io.pins.gpio8, Level::Low);
    rst.set_high();

    // Define the SPI pins and create the SPI interface
    let sck = io.pins.gpio12;
    let miso = io.pins.gpio11;
    let mosi = io.pins.gpio13;
    let cs = io.pins.gpio10;
    let spi = Spi::new(peripherals.SPI2, 100_u32.kHz(), SpiMode::Mode0).with_pins(
        sck,
        mosi,
        miso,
        hal::gpio::NoPin,
    );

    let cs_output = Output::new(cs, Level::High);
    let spi_device = ExclusiveDevice::new_no_delay(spi, cs_output).unwrap();

    let mut buffer = [0_u8; 512];

    // Define the display interface with no chip select
    let di = SpiInterface::new(spi_device, dc, &mut buffer);

    // Define the display from the display interface and initialize it
    let mut display = Builder::new(ILI9486Rgb565, di)
        .reset_pin(rst)
        .init(&mut delay)
        .unwrap();

    // Make the display all black
    display.clear(Rgb565::BLACK).unwrap();