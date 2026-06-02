use defmt::Format;
use embassy_stm32::gpio::{Input, Output};

pub struct Snes {
    clk: Output<'static>,
    data: Input<'static>,
    latch: Output<'static>
}

#[derive(Copy, Clone, PartialEq, Default)]
pub struct SnesState {
    up: bool, down: bool, left: bool, right: bool,
    a: bool, b: bool, x: bool, y: bool,
    l: bool, r: bool,
    select: bool, start: bool
}

impl Snes {
    pub fn new(
        clk: Output<'static>,
        data: Input<'static>,
        latch: Output<'static>
    ) -> Self {
        Self { clk, data, latch }
    }

    pub fn read(&mut self) -> SnesState {
        self.latch.set_high();
        self.latch.set_low();

        let mut n = 0;
        for _ in 0..12 {
            n <<= 1;
            if self.data.is_low() { n += 1 }
            self.clk.toggle();
            self.clk.toggle();
        }
        n.into()
    }
}

macro_rules! fields_from_bits {
    ($value:ident, $($bit:literal => $field:ident),*) => {
        {
            let mut state = SnesState::default();
            $(
                state.$field = $value & (1 << $bit) != 0;
            )*
            state
        }
    };
}

impl From<i32> for SnesState {
    fn from(value: i32) -> Self {
        fields_from_bits!(value,
            0 => r,
            1 => l,
            2 => x,
            3 => a,
            4 => right,
            5 => left,
            6 => down,
            7 => up,
            8 => start,
            9 => select,
            10 => y,
            11 => b)
    }
}

macro_rules! print_fields {
    ($fmt:ident, $self:ident, $($field:tt),*) => {
        $(
            if($self.$field) { defmt::write!($fmt, "{} ", stringify!($field)) }
        )*
    }
}

impl Format for SnesState {
    fn format(&self, fmt: defmt::Formatter) {
        print_fields!(fmt, self, up, down, left, right, a, b, x, y, l, r, select, start);
    }
}
