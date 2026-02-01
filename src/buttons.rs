use embassy_futures::select::{Either4::*, select4};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Timer};
use embedded_hal_async::digital::Wait;
use esp_hal::gpio::Input;

pub enum ButtonEvent {
    Button0,
    Button1,
    Button2,
    Button3,
}

static BUTTON_CHANNEL: Channel<CriticalSectionRawMutex, ButtonEvent, 18> = Channel::new();

#[embassy_executor::task]
pub async fn task(
    mut button0: Input<'static>,
    mut button1: Input<'static>,
    mut button2: Input<'static>,
    mut button3: Input<'static>,
) {
    let debounce_period = Duration::from_millis(50);
    let mut button0 = async_debounce::Debouncer::new(button0, debounce_period);
    let mut button1 = async_debounce::Debouncer::new(button1, debounce_period);
    let mut button2 = async_debounce::Debouncer::new(button2, debounce_period);
    let mut button3 = async_debounce::Debouncer::new(button3, debounce_period);

    let button_channel_sender = BUTTON_CHANNEL.sender();
    loop {
        let event = select4(
            button0.wait_for_falling_edge(),
            button1.wait_for_falling_edge(),
            button2.wait_for_falling_edge(),
            button3.wait_for_falling_edge(),
        )
        .await;

        match event {
            First(_) => {
                defmt::info!("Button 0 pressed");
                button_channel_sender.send(ButtonEvent::Button0).await;
                //Timer::after_millis(75).await;
                //button0.wait_for_high().await;
            }
            Second(_) => {
                defmt::info!("Button 1 pressed");
                button_channel_sender.send(ButtonEvent::Button1).await;
                //Timer::after_millis(75).await;
                //button1.wait_for_high().await;
            }
            Third(_) => {
                defmt::info!("Button 2 pressed");
                button_channel_sender.send(ButtonEvent::Button2).await;
                //Timer::after_millis(75).await;
                //button2.wait_for_high().await;
            }
            Fourth(_) => {
                defmt::info!("Button 3 pressed");
                button_channel_sender.send(ButtonEvent::Button3).await;
            }
        }
        Timer::after_millis(75).await;
    }
}

pub fn button_event_receiver() -> embassy_sync::channel::DynamicReceiver<'static, ButtonEvent> {
    BUTTON_CHANNEL.dyn_receiver()
}
