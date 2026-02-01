use embassy_futures::select::{Either4::*, select4};
use esp_hal::gpio::Input;

#[embassy_executor::task]
pub async fn task(
    mut button0: Input<'static>,
    mut button1: Input<'static>,
    mut button2: Input<'static>,
    mut button3: Input<'static>,
) {
    loop {
        let event = select4(
            button0.wait_for_falling_edge(),
            button1.wait_for_falling_edge(),
            button2.wait_for_falling_edge(),
            button3.wait_for_falling_edge(),
        )
        .await;

        match event {
            First(()) => {
                defmt::info!("Button 0 pressed");
            }
            Second(()) => {
                defmt::info!("Button 1 pressed");
            }
            Third(()) => {
                defmt::info!("Button 2 pressed");
            }
            Fourth(()) => {
                defmt::info!("Button 3 pressed");
            }
        }
    }
}
