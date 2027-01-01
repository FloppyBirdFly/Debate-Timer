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
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::iso_8859_7::FONT_5X8;
use embedded_graphics::mono_font::iso_8859_10::FONT_10X20;
use embedded_graphics::text::Text;
use esp_hal::peripherals::{self, Peripherals};
use esp_hal::delay::Delay;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Io, Output, OutputConfig, Input, InputConfig, Level, Pull};
use esp_hal::timer::timg::TimerGroup;
use esp_hal::analog::adc::{Adc, Attenuation, AdcConfig};
use esp_hal::rtc_cntl::{Rtc};
use esp_hal::spi::{Mode, master::Spi};
use embedded_hal_bus::spi::ExclusiveDevice;
use core::ffi::c_str::Display;
use core::fmt::Write;
use log::{error, info};
use heapless::String;
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    Builder
};
use embassy_sync::signal::Signal;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embedded_graphics::{
    pixelcolor::Rgb565, 
    primitives::{Circle, Primitive, PrimitiveStyle, Triangle, Rectangle, RoundedRectangle}, 
    prelude::*,
    text::Alignment,
};
use embassy_futures::join::{join};
const BACKGROUND: Rgb565 = Rgb565::new(29,61,30);
const TEXT: Rgb565 = Rgb565::new(2, 15, 8);
const POP: Rgb565 = Rgb565::new(27, 21, 7);
static REMAINING_MINUTES: Signal<CriticalSectionRawMutex, usize> = Signal::new();
static REMAINING_SECONDS: Signal<CriticalSectionRawMutex, usize> = Signal::new();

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
    let config:esp_hal::Config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let p: Peripherals = esp_hal::init(config);

    // Logs on USB-Serial-JTAG. `esp_log::init_uart!` logs on UART0 instead.
    esp_log::init_usb!(p);

    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0);

    info!("Embassy initialized!");
    //thank you almindor on GitHub for the display initialization!!! made it way easier
    let io = Io::new(p.GPIO, p.IO_MUX);
    // Disable the RTC and TIMG watchdog timers
    let mut rtc = Rtc::new(p.LPWR);
    let timer_group0 = TimerGroup::new(p.TIMG0);
    let mut wdt0 = timer_group0.wdt;
    let timer_group1 = TimerGroup::new(p.TIMG1);
    let mut wdt1 = timer_group1.wdt;
    rtc.swd.disable();
    rtc.rwdt.disable();
    wdt0.disable();
    wdt1.disable();
    let outputconfig = OutputConfig::default();
    // Define the delay struct, needed for the display driver
    let mut delay = Delay::new();

    // Define the Data/Command select pin as a digital output
    let dc = Output::new(pin.gpio.gpio20, Level::Low, outputconfig);

    // Define the SPI pins and create the SPI interface
    let clk = io.pin.gpio8;
    let mosi = io.pin.gpio13;
    let spi = Spi::new(p.SPI1, 100_u32.kHz(), Mode::Mode0).with_pins(
        clk,
        mosi,
        esp_hal::gpio::NoPin,
    );
    let spi_device = ExclusiveDevice::new_no_delay(spi, cs_output).unwrap();

    let mut buffer = [0_u8; 512];

    // Define the display interface with no chip select
    let di = SpiInterface::new(spi_device, dc, &mut buffer);

    // Define the display from the display interface and initialize it
    let mut display = Builder::new(ST7789Rgb565, di)
        .init(&mut delay).unwrap();
    display.clear(BACKGROUND).unwrap();

    // TODO: Spawn some tasks
    let spawner = spawner;
    mode(&mut display, &mut p).await;

    loop {    
        Timer::after(Duration::from_secs(15 * 60)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/ tree/esp-hal-v1.3.0/examples
}
async fn timer (minutes: &mut usize, seconds: &mut usize, going: bool) -> (usize, usize) {
    let mut remaining_total = (*minutes*60) + *seconds;
    let mut ticker = Ticker::every(Duration::from_secs(1));
    while remaining_total > 0 && going {
        ticker.next().await;
        remaining_total -= 1;
        //need to give minutes back correctly if timer is paused
        *minutes = remaining_total/60;
        *seconds = remaining_total%60;
        REMAINING_MINUTES.signal(*minutes);
        REMAINING_SECONDS.signal(*seconds);
    }
    (*minutes, *seconds)
}

//switches modes
async fn mode <D> (display: &mut D, p: &mut Peripherals) {
    //let modes: [&str; 6] = ["Clock", "Timer", "Stopwatch","Worlds", "PF", "LD"];
    let sw1 = Input::new(p.GPIO5, InputConfig::default().with_pull(Pull::Up));
    let mut current_mode: usize= 0;
    loop {
        match current_mode % 6 {
            //0 => time().await,  implement later
            //1 => custom().await,
            //2 => stopwatch().await,
            3 => worlds().await,
            4 => pf().await,
            5 => ld().await,
            _ => {}
        }    
        sw1.wait_for_low().await;
        current_mode += 1;
        sw1.wait_for_high().await;
    }
}
struct Speech {
    mode: &'static str,
    name: &'static str,
    minutes: usize,
    seconds: usize,
    going: bool,
} 

impl Speech {
    async fn render<D> (&self, display: &mut D) {
    let mut formatted_going_false: String<16> = String::new();
    write!(&mut formatted_going_false, "{:02}: {:02}", self.minutes, self.seconds).unwrap();
    loop {
    if self.going == false {
        display.clear(BACKGROUND).unwrap();
        Text::with_alignment(&formatted_going_false, Point::new(160, 120), MonoTextStyle::new(&FONT_10X20, TEXT), Alignment::Center)
            .draw(&mut display)
            .unwrap();
        Text::with_alignment(&self.mode, Point::new(3, 229), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Right)
            .draw(&mut display)
            .unwrap();
        Text::with_alignment(&self.name, Point::new(317, 229), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Left)
            .draw(&mut display)
            .unwrap();
        /* PLACEHOLDER FOR TIME IN TOP LEFT CORNER
        Text::with_alignment(&time, Point::new(3, 3), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Right)
            .draw(&mut display)
            .unwrap(); 
        */
        
    } else if self.going == true {
        let mut formatted_going_true: String<16> = String::new();
        write!(formatted_going_true, );
        loop {
        display.clear(BACKGROUND).unwrap();
        Text::with_alignment(&formatted_going_true, Point::new(160, 120), MonoTextStyle::new(&FONT_10X20, TEXT), Alignment::Center)
            .draw(&mut display)
            .unwrap();
        Text::with_alignment(&mode, Point::new(3, 229), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Right)
            .draw(&mut display)
            .unwrap();
        Text::with_alignment(&self.name, Point::new(317, 229), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Left)
            .draw(&mut display)
            .unwrap();
        }
        /* PLACEHOLDER FOR TIME IN TOP LEFT CORNER
        Text::with_alignment(&time, Point::new(3, 3), MonoTextStyle::new(&FONT_5X8, TEXT), Alignment::Right)
            .draw(&mut display)
            .unwrap(); 
        */
    }

    }
    }
    async fn time_logic (&mut self) {
    let sw2 = Input::new(p.GPIO6, InputConfig::default().with_pull(Pull::Up)); 
    loop {
        sw2.wait_for_low().await;
        self.going = true;
        timer(&mut self.minutes, &mut self.seconds, self.going);
        sw2.wait_for_high().await;
        sw2.wait_for_low().await;
        self.going = false;
        sw2.wait_for_high().await;
    }
    }
}

async fn worlds () {
    let mut sw1 = Input::new(p.GPIO5, InputConfig::default().with_pull(Pull::Up));
    let mut sw3 = Input::new(p.GPIO4, InputConfig::default().with_pull(Pull::Up));
    let mut sw4 = Input::new(p.GPIO3, InputConfig::default().with_pull(Pull::Up));
    let mut speech: usize = 0;
    let mut prop1 = Speech {
        mode: "Worlds",
        name: "Prop 1", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut opp1 = Speech {
        mode: "Worlds",
        name: "Opp 1", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut prop2 = Speech {
        mode: "Worlds",
        name: "Prop 2", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut opp2 = Speech {
        mode: "Worlds",
        name: "Opp 2", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut prop3 = Speech {
        mode: "Worlds",
        name: "Prop 3", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut opp3 = Speech {
        mode: "Worlds",
        name: "Opp 3", 
        minutes: 8, 
        seconds: 0, 
        going: false
    };
    let mut oppreply = Speech {
        mode: "Worlds",
        name: "Opp Reply", 
        minutes: 4, 
        seconds: 0, 
        going: false
    };
    let mut propreply = Speech {
        mode: "Worlds",
        name: "Prop Reply", 
        minutes: 4, 
        seconds: 0, 
        going: false
    };
    loop {
        match speech % 8 {
            0 => { prop1.time_logic().await; prop1.render().await; },
            1 => { opp1.time_logic().await; opp1.render().await; },
            2 => { prop2.time_logic().await; prop2.render().await; },
            3 => { opp2.time_logic().await; opp2.render().await; },
            4 => { prop3.time_logic().await; prop3.render().await; },
            5 => { opp3.time_logic().await; opp3.render().await; },
            6 => { oppreply.time_logic().await; oppreply.render().await; },
            7 => { propreply.time_logic().await; propreply.render().await; },
            _ => {},
        }    

    //oooo embassy join is a thing
    join(sw1.wait_for_low(), sw4.wait_for_low()).await;
    speech += 1;
    join(sw1.wait_for_high(), sw4.wait_for_high()).await;
    join(sw1.wait_for_low(), sw3.wait_for_low()).await;
    speech -= 1;
    join(sw1.wait_for_high(), sw3.wait_for_high()).await;
    }
}
async fn pf () {
    let mut sw1 = Input::new(p.GPIO5, InputConfig::default().with_pull(Pull::Up));
    let mut sw3 = Input::new(p.GPIO4, InputConfig::default().with_pull(Pull::Up));
    let mut sw4 = Input::new(p.GPIO3, InputConfig::default().with_pull(Pull::Up));
    let mut speech: usize = 0;
    let mut constructive1 = Speech {
        mode: "PF",
        name: "Constructive 1",
        minutes: 4,
        seconds: 0,
        going: false
    };
    let mut constructive2 = Speech {
        mode: "PF",
        name: "Constructive 2",
        minutes: 4,
        seconds: 0,
        going: false
    };
    let mut first_crossfire = Speech {
        mode: "PF",
        name: "1st Crossfire",
        minutes: 3,
        seconds: 0,
        going: false
    };
    let mut rebuttal1 = Speech {
        mode: "PF",
        name: "Rebuttal 1",
        minutes: 4,
        seconds: 0,
        going: false
    };
    let mut rebuttal2 = Speech {
        mode: "PF",
        name: "Rebuttal 2",
        minutes: 4,
        seconds: 0,
        going: false
    };
    let mut second_crossfire = Speech {
        mode: "PF",
        name: "2nd Crossfire",
        minutes: 3,
        seconds: 0,
        going: false
    };
    let mut summary1 = Speech {
        mode: "PF",
        name: "Summary 1",
        minutes: 3,
        seconds: 0,
        going: false
    };
    let mut summary2 = Speech {
        mode: "PF",
        name: "Summary 2",
        minutes: 3,
        seconds: 0,
        going: false
    };
    let mut grand_crossfire = Speech {
        mode: "PF",
        name: "Grand Crossfire",
        minutes: 3,
        seconds: 0,
        going: false
    };
    let mut final_focus1 = Speech {
        mode: "PF",
        name: "Final Focus 1",
        minutes: 2,
        seconds: 0,
        going: false
    };
    let mut final_focus2 = Speech {
        mode: "PF",
        name: "Final Focus 2",
        minutes: 2,
        seconds: 0,
        going: false
    };
    loop {
        match speech % 11 {
            0 => { constructive1.time_logic().await; constructive1.render().await; },
            1 => { constructive2.time_logic().await; constructive2.render().await; },
            2 => { first_crossfire.time_logic().await; first_crossfire.render().await; },
            3 => { rebuttal1.time_logic().await; rebuttal1.render().await; },
            4 => { rebuttal2.time_logic().await; rebuttal2.render().await; },
            5 => { second_crossfire.time_logic().await; second_crossfire.render().await; },
            6 => { summary1.time_logic().await; summary1.render().await; },
            7 => { summary2.time_logic().await; summary2.render().await; },
            8 => { grand_crossfire.time_logic().await; grand_crossfire.render().await; },
            9 => { final_focus1.time_logic().await; final_focus1.render().await; },
            10 => { final_focus2.time_logic().await; final_focus2.render().await; },
            _ => {},
        }

        join(sw1.wait_for_low(), sw4.wait_for_low()).await;
        speech += 1;
        join(sw1.wait_for_high(), sw4.wait_for_high()).await;
        join(sw1.wait_for_low(), sw3.wait_for_low()).await;
        speech -= 1;
        join(sw1.wait_for_high(), sw3.wait_for_high()).await;
    }
}
async fn ld () {
    let mut sw1 = Input::new(p.GPIO5, InputConfig::default().with_pull(Pull::Up));
    let mut sw3 = Input::new(p.GPIO4, InputConfig::default().with_pull(Pull::Up));
    let mut sw4 = Input::new(p.GPIO3, InputConfig::default().with_pull(Pull::Up));
    let mut speech: usize = 0;
    let mut oneac = Speech {
        mode: "LD",
        name: "1AC", 
        minutes: 6, 
        seconds: 0, 
        going: false
    };
    let mut negcross = Speech {
        mode: "LD",
        name: "Neg Cross", 
        minutes: 3, 
        seconds: 0, 
        going: false
    };
    let mut onenc = Speech {
        mode: "LD",
        name: "1NC", 
        minutes: 7, 
        seconds: 0, 
        going: false
    };
    let mut affcross = Speech {
        mode: "LD",
        name: "Aff Cross", 
        minutes: 3, 
        seconds: 0, 
        going: false
    };
    let mut onear = Speech {
        mode: "LD",
        name: "1AR", 
        minutes: 4, 
        seconds: 0, 
        going: false
    };
    let mut twonr = Speech {
        mode: "LD",
        name: "2NR", 
        minutes: 6, 
        seconds: 0, 
        going: false
    };
    let mut twoar = Speech {
        mode: "LD",
        name: "2AR", 
        minutes: 3, 
        seconds: 0, 
        going: false
    };
    loop {
        match speech % 7 {
            0 => { oneac.time_logic().await; oneac.render().await; },
            1 => { negcross.time_logic().await; negcross.render().await; },
            2 => { onenc.time_logic().await; onenc.render().await; },
            3 => { affcross.time_logic().await; affcross.render().await; },
            4 => { onear.time_logic().await; onear.render().await; },
            5 => { twonr.time_logic().await; twonr.render().await; },
            6 => { twoar.time_logic().await; twoar.render().await; },
            _ => {},
        }    

    //oooo embassy join is a thing
    join(sw1.wait_for_low(), sw4.wait_for_low()).await;
    speech += 1;
    join(sw1.wait_for_high(), sw4.wait_for_high()).await;
    join(sw1.wait_for_low(), sw3.wait_for_low()).await;
    speech -= 1;
    join(sw1.wait_for_high(), sw3.wait_for_high()).await;
    }
}
/* implement when recieved
fn battery_read() {
    loop {
    let mut adc1_config = AdcConfig::new();
    let mut pin = adc1_config.enable_pin(p.GPIO2, Attenuation::_11dB);
    let mut adc1 = Adc::new(p.ADC1, adc1_config)?;

    loop {
        let pin_value = nb::block!(adc1.read_oneshot(&mut pin))?;
        }
    }
} 
*/
