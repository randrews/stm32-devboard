use core::fmt::{Display, Formatter};
use defmt::Format;
use embassy_stm32::gpio::Input;
use embassy_stm32::lptim::pwm::Output;

pub struct Atari {
    up: Input<'static>,
    down: Input<'static>,
    left: Input<'static>,
    right: Input<'static>,
    button: Input<'static>
}

#[derive(Copy, Clone, PartialEq, Default)]
pub struct AtariState {
    up: bool, down: bool, left: bool, right: bool, button: bool
}

impl Atari {
    pub fn new(
        up: Input<'static>,
        down: Input<'static>,
        left: Input<'static>,
        right: Input<'static>,
        button: Input<'static>
    ) -> Self {
        Self {
            up, down, left, right, button
        }
    }

    pub fn read(&self) -> AtariState {
        AtariState {
            up: self.up.is_low(),
            down: self.down.is_low(),
            left: self.left.is_low(),
            right: self.right.is_low(),
            button: self.button.is_low(),
        }
    }
}

impl Format for AtariState {
    fn format(&self, fmt: defmt::Formatter) {
        defmt::write!(fmt, "{}{}{}",
               match (self.up, self.down) {
                   (true, false) => "up ",
                   (false, true) => "down ",
                   (false, false) => "",
                   (true, true) => ""
               },
               match (self.left, self.right) {
                   (true, false) => "left ",
                   (false, true) => "right ",
                   (false, false) => "",
                   (true, true) => ""
               },
               match self.button {
                   true => "fire!",
                   false => ""
               }
        )
    }
}
