//! Thin GPIO input/output wrappers.

use esp_idf_svc::hal::gpio::{Input, InputPin, Level, Output, OutputPin, PinDriver, Pull};

pub struct OutputPinCore<'d> {
    driver: PinDriver<'d, Output>,
}

pub struct InputPinCore<'d> {
    driver: PinDriver<'d, Input>,
}

impl<'d> InputPinCore<'d> {
    pub fn new<T>(pin: T, pull_mode: Pull) -> anyhow::Result<Self>
    where
        T: InputPin + 'd,
    {
        Ok(Self {
            driver: PinDriver::input(pin, pull_mode)?,
        })
    }

    pub fn now(&self) -> Level {
        self.driver.get_level()
    }
}

impl<'d> OutputPinCore<'d> {
    pub fn new<T>(pin: T) -> anyhow::Result<Self>
    where
        T: OutputPin + 'd,
    {
        Ok(Self {
            driver: PinDriver::output(pin)?,
        })
    }

    pub fn set_state(&mut self, state: bool) -> anyhow::Result<()> {
        if state {
            self.driver.set_high()?;
        } else {
            self.driver.set_low()?;
        }
        Ok(())
    }

    pub fn high(&mut self) -> anyhow::Result<()> {
        self.driver.set_high()?;
        Ok(())
    }

    pub fn low(&mut self) -> anyhow::Result<()> {
        self.driver.set_low()?;
        Ok(())
    }
}
