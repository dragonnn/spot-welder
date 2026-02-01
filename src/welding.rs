use crate::config;
use crate::storage;
use embassy_futures::select::{Either::*, select};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::watch::Watch;
use embassy_time::Timer;
use esp_hal::gpio::{Input, Output};

static WELDING: Watch<CriticalSectionRawMutex, bool, 8> = Watch::new();

pub async fn task(
    mut welding_button: Input<'static>,
    mut welding_out: Output<'static>,
    mut led: Output<'static>,
    storage: crate::storage::Storage,
) -> ! {
    welding_out.set_low();

    let mut config: config::Config = storage
        .read(&storage::Key::Config)
        .await
        .unwrap_or_default();
    let welding_watch = WELDING.sender();
    loop {
        match select(
            welding_button.wait_for_falling_edge(),
            config::wait_for_config_change(),
        )
        .await
        {
            First(_) => {
                led.set_high();
                welding_watch.send(true);
                for i in 0..config.pre_weld_count {
                    defmt::info!("Pre-weld pulse {}", i);
                    welding_out.set_high();
                    Timer::after_millis(config.pre_weld_time_ms as u64).await;
                    welding_out.set_low();
                    Timer::after_millis(config.pre_weld_time_ms as u64).await;
                }

                for i in 0..config.weld_count {
                    defmt::info!("Weld pulse {}", i);
                    welding_out.set_high();
                    Timer::after_millis(config.weld_time_ms as u64).await;
                    welding_out.set_low();
                    Timer::after_millis(config.weld_time_ms as u64).await;
                }

                defmt::info!("Welding button pressed");
                welding_watch.send(false);
                Timer::after_secs(5).await;
                led.set_low();
            }
            Second(_) => {
                config = config::get_config().await;
            }
        }
    }
}

pub fn welding_event_receiver() -> embassy_sync::watch::DynReceiver<'static, bool> {
    WELDING.dyn_receiver().unwrap()
}
