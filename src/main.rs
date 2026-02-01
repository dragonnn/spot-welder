#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

//use bt_hci::controller::ExternalController;
//use esp_radio::ble::controller::BleConnector;
//use trouble_host::prelude::*;

//const CONNECTIONS_MAX: usize = 1;
//const L2CAP_CHANNELS_MAX: usize = 1;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Input, InputConfig, Pull};
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::timer::timg::TimerGroup;

use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use ssd1306::mode::BufferedGraphicsModeAsync;
use ssd1306::{I2CDisplayInterface, Ssd1306Async, prelude::*};

use panic_rtt_target as _;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use static_cell::StaticCell;

mod adc;
mod buttons;
mod config;
mod display;
mod storage;
mod welding;

macro_rules! mk_static {
    ($t:ty,$val:expr) => {{
        static STATIC_CELL: static_cell::StaticCell<$t> = static_cell::StaticCell::new();
        #[deny(unused_attributes)]
        let x = STATIC_CELL.uninit().write(($val));
        x
    }};
}

pub(crate) use mk_static;

extern crate alloc;

pub type Display = Ssd1306Async<
    I2CInterface<
        I2cDevice<
            'static,
            CriticalSectionRawMutex,
            esp_hal::i2c::master::I2c<'static, esp_hal::Async>,
        >,
    >,
    DisplaySize128x32,
    BufferedGraphicsModeAsync<DisplaySize128x32>,
>;

pub type Adc =
    esp_hal::analog::adc::Adc<'static, esp_hal::peripherals::ADC1<'static>, esp_hal::Async>;

pub type BatteryPin = esp_hal::analog::adc::AdcPin<
    esp_hal::peripherals::GPIO4<'static>,
    esp_hal::peripherals::ADC1<'static>,
>;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 1.2.0

    rtt_target::rtt_init_defmt!();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 66320);
    // COEX needs more RAM - so we've added some more
    //esp_alloc::heap_allocator!(size: 64 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_interrupt =
        esp_hal::interrupt::software::SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_interrupt.software_interrupt0);

    info!("Embassy initialized!");

    /*let radio_init = esp_radio::init().expect("Failed to initialize Wi-Fi/BLE controller");
    let (mut _wifi_controller, _interfaces) =
        esp_radio::wifi::new(&radio_init, peripherals.WIFI, Default::default())
            .expect("Failed to initialize Wi-Fi controller");
    // find more examples https://github.com/embassy-rs/trouble/tree/main/examples/esp32
    let transport = BleConnector::new(&radio_init, peripherals.BT, Default::default()).unwrap();
    let ble_controller = ExternalController::<_, 1>::new(transport);
    let mut resources: HostResources<DefaultPacketPool, CONNECTIONS_MAX, L2CAP_CHANNELS_MAX> =
        HostResources::new();
    let _stack = trouble_host::new(ble_controller, &mut resources);*/

    // TODO: Spawn some tasks
    let _ = spawner;

    let scl = peripherals.GPIO0;
    let sda = peripherals.GPIO1;

    let i2c =
        esp_hal::i2c::master::I2c::new(peripherals.I2C0, esp_hal::i2c::master::Config::default())
            .unwrap()
            .with_scl(scl)
            .with_sda(sda)
            .into_async();

    static I2C: StaticCell<
        Mutex<CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>,
    > = StaticCell::new();

    let i2c = I2C.init(Mutex::new(i2c));

    let display_i2c = I2cDevice::new(i2c);
    let display_interface = I2CDisplayInterface::new(display_i2c);
    let display: Display = Ssd1306Async::new(
        display_interface,
        DisplaySize128x32,
        DisplayRotation::Rotate180,
    )
    .into_buffered_graphics_mode();

    let led = Output::new(peripherals.GPIO8, Level::Low, OutputConfig::default());

    let welding_out = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());

    let button0 = Input::new(
        peripherals.GPIO9,
        InputConfig::default().with_pull(Pull::Up),
    );

    let button1 = Input::new(
        peripherals.GPIO10,
        InputConfig::default().with_pull(Pull::Up),
    );

    let button2 = Input::new(
        peripherals.GPIO20,
        InputConfig::default().with_pull(Pull::Up),
    );

    let button3 = Input::new(
        peripherals.GPIO21,
        InputConfig::default().with_pull(Pull::Up),
    );

    let weld_button = Input::new(
        peripherals.GPIO7,
        InputConfig::default().with_pull(Pull::Up),
    );

    let mut adc_config = esp_hal::analog::adc::AdcConfig::default();

    let battery_pin =
        adc_config.enable_pin(peripherals.GPIO4, esp_hal::analog::adc::Attenuation::_11dB);

    let adc = esp_hal::analog::adc::Adc::new(peripherals.ADC1, adc_config).into_async();

    let storage = storage::init(peripherals.FLASH).await;

    let config: config::Config = storage
        .read(&storage::Key::Config)
        .await
        .unwrap_or_default();

    config::set_config(config).await;

    spawner.must_spawn(buttons::task(button0, button1, button2, button3));
    spawner.must_spawn(display::task(display, storage));
    spawner.must_spawn(adc::task(adc, battery_pin));

    welding::task(weld_button, welding_out, led, storage).await;
    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.0.0/examples
}
