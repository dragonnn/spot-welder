use core::fmt::Write as _;

use defmt::{Format, error, info, warn};
use embassy_futures::select::{Either4::*, select4};
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::{
    image::{Image, ImageRaw},
    mono_font::{MonoTextStyleBuilder, ascii::FONT_6X13 as FONT},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};
use heapless::String;
use ssd1306::{I2CDisplayInterface, Ssd1306Async, prelude::*};

use crate::BoardDisplay;

#[embassy_executor::task]
pub async fn task(mut display: BoardDisplay) {
    let mut line_buffer = String::<128>::new();

    loop {
        if let Err(err) = display.init().await {
            error!("Display init error: {:?}", err);
            Timer::after_secs(10).await;
        } else {
            display.flush().await.ok();

            loop {
                line_buffer.clear();
                write!(
                    &mut line_buffer,
                    "Display since {}",
                    Instant::now().as_secs()
                )
                .unwrap();

                display.clear_buffer();
                display.set_display_on(true).await.ok();
                let text_style = MonoTextStyleBuilder::new()
                    .font(&FONT)
                    .text_color(BinaryColor::On)
                    .build();

                Text::with_baseline(&line_buffer, Point::zero(), text_style, Baseline::Top)
                    .draw(&mut display)
                    .unwrap();

                line_buffer.clear();

                Text::with_baseline(&line_buffer, Point::new(0, 16), text_style, Baseline::Top)
                    .draw(&mut display)
                    .unwrap();
                display.flush().await.unwrap();
                Timer::after(Duration::from_secs(1)).await;
            }
        }
    }
}
