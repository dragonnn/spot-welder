use core::fmt::Write as _;

use crate::buttons::ButtonEvent;
use crate::storage;
use defmt::{Format, error, info, warn};
use embassy_futures::select::{Either, Either3::*, select, select3};
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::{
    image::{Image, ImageRaw},
    mono_font::{MonoTextStyleBuilder, ascii::FONT_5X7 as FONT},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};
use heapless::String;
use ssd1306::{I2CDisplayInterface, Ssd1306Async, prelude::*};

use crate::Display;

use crate::adc;
use crate::config::*;
use crate::welding;

#[derive(Format, Default)]
pub enum EditConfig {
    #[default]
    PreWeldTimeMs,
    PreWeldCount,
    WeldTimeMs,
    WeldCount,
}

impl EditConfig {
    pub fn next(&self) -> Self {
        match self {
            EditConfig::PreWeldTimeMs => EditConfig::PreWeldCount,
            EditConfig::PreWeldCount => EditConfig::WeldTimeMs,
            EditConfig::WeldTimeMs => EditConfig::WeldCount,
            EditConfig::WeldCount => EditConfig::PreWeldTimeMs,
        }
    }

    pub fn previous(&self) -> Self {
        match self {
            EditConfig::PreWeldTimeMs => EditConfig::WeldCount,
            EditConfig::PreWeldCount => EditConfig::PreWeldTimeMs,
            EditConfig::WeldTimeMs => EditConfig::PreWeldCount,
            EditConfig::WeldCount => EditConfig::WeldTimeMs,
        }
    }

    pub fn is_pre_weld_time_ms(&self) -> bool {
        matches!(self, EditConfig::PreWeldTimeMs)
    }

    pub fn is_pre_weld_count(&self) -> bool {
        matches!(self, EditConfig::PreWeldCount)
    }

    pub fn is_weld_time_ms(&self) -> bool {
        matches!(self, EditConfig::WeldTimeMs)
    }

    pub fn is_weld_count(&self) -> bool {
        matches!(self, EditConfig::WeldCount)
    }
}

#[embassy_executor::task]
pub async fn task(mut display: Display, mut storage: storage::Storage) {
    let mut config = get_config().await;

    let button_event_receiver = crate::buttons::button_event_receiver();
    let mut welding_event_receiver = crate::welding::welding_event_receiver();

    let mut line_buffer = String::<128>::new();

    let mut edit_config = EditConfig::default();

    display.init().await.unwrap();

    let text_default = MonoTextStyleBuilder::new()
        .font(&FONT)
        .text_color(BinaryColor::On)
        .background_color(BinaryColor::Off)
        .build();

    let text_underline = MonoTextStyleBuilder::new()
        .font(&FONT)
        .text_color(BinaryColor::On)
        .background_color(BinaryColor::Off)
        .underline()
        .build();

    let mut battery_current = adc::get_battery_current();
    let mut battery_min = adc::get_battery_min();

    loop {
        loop {
            display.clear(BinaryColor::Off).unwrap();

            line_buffer.clear();
            write!(&mut line_buffer, "PRE:").unwrap();

            Text::with_baseline(&line_buffer, Point::zero(), text_default, Baseline::Top)
                .draw(&mut display)
                .unwrap();
            line_buffer.clear();

            write!(&mut line_buffer, "{}ms", config.pre_weld_time_ms,).unwrap();
            let style = if edit_config.is_pre_weld_time_ms() {
                text_underline
            } else {
                text_default
            };
            Text::with_baseline(&line_buffer, Point::new(30, 0), style, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            line_buffer.clear();
            write!(&mut line_buffer, "x{}", config.pre_weld_count,).unwrap();
            let style = if edit_config.is_pre_weld_count() {
                text_underline
            } else {
                text_default
            };

            Text::with_baseline(&line_buffer, Point::new(70, 0), style, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            line_buffer.clear();
            write!(&mut line_buffer, "WELD:").unwrap();
            Text::with_baseline(&line_buffer, Point::new(0, 9), text_default, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            line_buffer.clear();
            let style = if edit_config.is_weld_time_ms() {
                text_underline
            } else {
                text_default
            };
            write!(&mut line_buffer, "{}ms", config.weld_time_ms,).unwrap();
            Text::with_baseline(&line_buffer, Point::new(30, 9), style, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            line_buffer.clear();
            let style = if edit_config.is_weld_count() {
                text_underline
            } else {
                text_default
            };
            write!(&mut line_buffer, "x{}", config.weld_count,).unwrap();
            Text::with_baseline(&line_buffer, Point::new(70, 9), style, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            line_buffer.clear();

            write!(
                &mut line_buffer,
                "BATT: {:.2}V MIN: {:.2}V",
                battery_current, battery_min
            )
            .unwrap();
            Text::with_baseline(&line_buffer, Point::new(0, 18), text_default, Baseline::Top)
                .draw(&mut display)
                .unwrap();

            display.flush().await.unwrap();

            match select3(
                welding_event_receiver.changed(),
                button_event_receiver.receive(),
                Timer::after_millis(500),
            )
            .await
            {
                First(welding) => {}
                Second(button) => match button {
                    ButtonEvent::Button0 => {
                        edit_config = edit_config.next();
                    }
                    ButtonEvent::Button1 => {
                        edit_config = edit_config.previous();
                    }
                    ButtonEvent::Button2 => {
                        if edit_config.is_pre_weld_time_ms() {
                            if config.pre_weld_time_ms >= 10 {
                                config.pre_weld_time_ms -= 10;
                            }
                        } else if edit_config.is_pre_weld_count() {
                            if config.pre_weld_count > 1 {
                                config.pre_weld_count -= 1;
                            }
                        } else if edit_config.is_weld_time_ms() {
                            if config.weld_time_ms >= 10 {
                                config.weld_time_ms -= 10;
                            }
                        } else if edit_config.is_weld_count() {
                            if config.weld_count > 1 {
                                config.weld_count -= 1;
                            }
                        }
                        storage.save(&storage::Key::Config, &config).await.ok();
                        set_config(config.clone()).await;
                    }
                    ButtonEvent::Button3 => {
                        if edit_config.is_pre_weld_time_ms() {
                            config.pre_weld_time_ms += 10;
                        } else if edit_config.is_pre_weld_count() {
                            config.pre_weld_count += 1;
                        } else if edit_config.is_weld_time_ms() {
                            config.weld_time_ms += 10;
                        } else if edit_config.is_weld_count() {
                            config.weld_count += 1;
                        }
                        storage.save(&storage::Key::Config, &config).await.ok();
                        set_config(config.clone()).await;
                    }
                },
                Third(_) => {}
            }
            battery_current = adc::get_battery_current();
            battery_min = adc::get_battery_min();
        }
    }
}
