use core::sync::atomic::{AtomicU16, Ordering};
use defmt::*;
use embassy_futures::select::{Either::*, select};
use embassy_time::{Duration, Timer};

use crate::welding;

static BATTERY_CURRENT: AtomicU16 = AtomicU16::new(0);
static BATTERY_MIN: AtomicU16 = AtomicU16::new(0);

#[embassy_executor::task]
pub async fn task(mut adc: super::Adc, mut battery: super::BatteryPin) {
    let mut welding_receiver = welding::welding_event_receiver();

    loop {
        match select(welding_receiver.changed(), Timer::after_secs(1)).await {
            First(welding) => {
                if welding {
                    let mut battery_min = adc.read_oneshot(&mut battery).await;
                    loop {
                        Timer::after_millis(10).await;
                        if let Some(false) = welding_receiver.try_changed() {
                            break;
                        }
                        let battery_current = adc.read_oneshot(&mut battery).await;
                        if battery_current < battery_min {
                            battery_min = battery_current;
                        }
                    }
                    BATTERY_MIN.store(battery_min, Ordering::Relaxed);
                }
            }
            Second(_) => {
                info!("Periodic battery current read");
                let battery_current = adc.read_oneshot(&mut battery).await;
                BATTERY_CURRENT.store(battery_current, Ordering::Relaxed);
            }
        }
    }
}

fn convert(raw: u16) -> f32 {
    raw as f32 * (3.3 / 4095.0) * 2.0
}

pub fn get_battery_current() -> f32 {
    convert(BATTERY_CURRENT.load(Ordering::Relaxed))
}

pub fn get_battery_min() -> f32 {
    convert(BATTERY_MIN.load(Ordering::Relaxed))
}
