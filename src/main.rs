#![no_std]
#![no_main]

mod framebuffer;

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{AfType, Flex, Level, Output, OutputType, Speed};
use embassy_stm32::time::Hertz;
use embassy_stm32::{pac, Config, Peri, Peripherals};
use embassy_stm32::dma::AnyChannel;
use embassy_stm32::interrupt::HPDMA1_CHANNEL0;
use embassy_stm32::ltdc::Ltdc;
use embassy_stm32::pac::HPDMA1;
use embassy_stm32::pac::rcc::vals::{Plldivst, Pllm};
use embassy_stm32::pac::xspi::vals::{CcrAdmode, CcrAdsize, CcrDmode, CcrImode, CcrIsize, Ckmode, Csht, Cssel, Fmode, Fthres, Mtyp};
use embassy_stm32::peripherals::{HPDMA1_CH0, LTDC, PN6, XSPI2};
use embassy_stm32::rcc::mux::Xspisel;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};
use crate::framebuffer::Framebuffer;

#[unsafe(link_section = ".axisram")]
static FBUF: Framebuffer = Framebuffer::new();

#[unsafe(link_section = ".xspiflash")]
static FRUIT: &str = "banana";

#[unsafe(link_section = ".xspiflash")]
static ARRAY: [u8; 300000] = [0x77; 300000];

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut config = Config::default();
    {
        use embassy_stm32::rcc::*;
        config.rcc.supply_config = SupplyConfig::DirectSMPS; // VITALLY IMPORTANT DO NOT REMOVE OR YOU WILL WASTE AN ENTIRE WEEKEND
        config.rcc.hse = Some(Hse {
            freq: Hertz(24_000_000),
            mode: HseMode::Oscillator,
        });
        config.rcc.pll1 = Some(Pll {
            source: PllSource::HSE,
            prediv: PllPreDiv::DIV3,
            mul: PllMul::MUL150,
            divp: Some(PllDiv::DIV2),
            divq: None,
            divr: None,
            divs: None, // ...Someday...
            divt: None,
        });
        config.rcc.sys = Sysclk::PLL1_P; // 600 Mhz
        config.rcc.ahb_pre = AHBPrescaler::DIV2; // 300 Mhz
        config.rcc.apb1_pre = APBPrescaler::DIV2; // 150 Mhz
        config.rcc.apb2_pre = APBPrescaler::DIV2; // 150 Mhz
        config.rcc.apb4_pre = APBPrescaler::DIV2; // 150 Mhz
        config.rcc.apb5_pre = APBPrescaler::DIV2; // 150 Mhz
        config.rcc.voltage_scale = VoltageScale::HIGH;

        config.rcc.pll3 = Some(Pll {
            source: PllSource::HSE,
            prediv: Pllm::DIV4,
            mul: PllMul::MUL25,
            divp: None,
            divq: None,
            divr: Some(PllDiv::DIV6),
            divs: None,
            divt: None
        });

        config.rcc.pll2 = Some(Pll {
            source: PllSource::HSE,
            prediv: Pllm::DIV2,
            mul: PllMul::MUL50,
            divp: None,
            divq: None,
            divr: None,
            divs: Some(Plldivst::DIV8),
            divt: None
        });
    }
    let p = embassy_stm32::init(config);

    // Init XSPI clocks: select PLL2.S for the AHB and enable XSPI on AHB5.
    // This is here so all the clock config is in one place
    pac::RCC.ahbperckselr().write(|w| w.set_xspi2sel(Xspisel::PLL2_S)); // Tell it to clock from pll2
    pac::RCC.ahb5enr().modify(|w| w.set_xspi2en(true)); // Enable the clock on abh5
    pac::PWR.csr2().modify(|r| r.set_en_xspim2(true)); // Power it as well

    info!("Hello World!");

    let (mut ltdc, mut backlight, mut enable) = set_pins(p);
    backlight.set_high();
    Timer::after_millis(10).await;
    enable.set_high();

    ltdc.init_layer(
        &embassy_stm32::ltdc::LtdcLayerConfig {
            layer: embassy_stm32::ltdc::LtdcLayer::Layer1,
            pixel_format: embassy_stm32::ltdc::PixelFormat::RGB565,
            window_x0: 0,
            window_x1: 320,
            window_y0: 0,
            window_y1: 240,
        },
        None,
    );

    ltdc.enable();

    FBUF.put_pixel(100, 100, 0xffff);
    FBUF.clear(0);
    // FBUF.fill_rect(50, 50, 50, 50, 0b00000_111111_11111);
    FBUF.circle(160, 120, 119, 0b11111_000000_11111);
    // FBUF.fill_rect(220, 150, 70, 30, 0b10000_111111_10000);
    // FBUF.fill_rect(200, 100, 70, 30, 0b10000_111111_10000);
    // FBUF.fill_rect(110, 50, 100, 50, 0b10000_111111_00000);
    // FBUF.fill_rect(0, 50, 320, 1, 0xffff);
    FBUF.display();

    loop {
        info!("hi");
        info!("{}", FRUIT);
        info!("{}", ARRAY[218934]);

        unsafe {
            let p = 0x7000_1230 as *const u32;
            info!("{}", *p);
        }
        //led.set_high();
        Timer::after_millis(1000).await;
    }
}

macro_rules! bind_peri_pin {
    ($device:ident, $peri:ident, $pin:ident => $function:ident) => {
        {
          let num = <embassy_stm32::peripherals::$pin as $function<embassy_stm32::peripherals::$device>>::af_num(&$peri.$pin);
          let mut flex = Flex::new($peri.$pin);
          flex.set_as_af_unchecked(num, AfType::output(OutputType::PushPull, Speed::VeryHigh));
          core::mem::forget(flex);
        }
    };
}

fn set_pins(p: Peripherals) -> (Ltdc<'static, LTDC>, Output<'static>, Output<'static>) {
    {
        use embassy_stm32::ltdc::*;
        bind_peri_pin!(LTDC, p, PF9 => R0Pin);
        bind_peri_pin!(LTDC, p, PF10 => R1Pin);
        bind_peri_pin!(LTDC, p, PF0 => R2Pin);
        bind_peri_pin!(LTDC, p, PB4 => R3Pin);
        bind_peri_pin!(LTDC, p, PB3 => R4Pin);
        bind_peri_pin!(LTDC, p, PA15 => R5Pin);
        bind_peri_pin!(LTDC, p, PG1 => R6Pin);
        bind_peri_pin!(LTDC, p, PG0 => R7Pin);
        bind_peri_pin!(LTDC, p, PF7 => G0Pin);
        bind_peri_pin!(LTDC, p, PF15 => G1Pin);
        bind_peri_pin!(LTDC, p, PA1 => G2Pin);
        bind_peri_pin!(LTDC, p, PA0 => G3Pin);
        bind_peri_pin!(LTDC, p, PB13 => G4Pin);
        bind_peri_pin!(LTDC, p, PB12 => G5Pin);
        bind_peri_pin!(LTDC, p, PB11 => G6Pin);
        bind_peri_pin!(LTDC, p, PB15 => G7Pin);
        bind_peri_pin!(LTDC, p, PF11 => B0Pin);
        bind_peri_pin!(LTDC, p, PG14 => B1Pin);
        bind_peri_pin!(LTDC, p, PA12 => B2Pin);
        bind_peri_pin!(LTDC, p, PA11 => B3Pin);
        bind_peri_pin!(LTDC, p, PA10 => B4Pin);
        bind_peri_pin!(LTDC, p, PA9 => B5Pin);
        bind_peri_pin!(LTDC, p, PA8 => B6Pin);
        bind_peri_pin!(LTDC, p, PA6 => B7Pin);
        bind_peri_pin!(LTDC, p, PG2 => HsyncPin);
        bind_peri_pin!(LTDC, p, PE11 => VsyncPin);
        bind_peri_pin!(LTDC, p, PG13 => ClkPin);
        bind_peri_pin!(LTDC, p, PB14 => DePin);
    }

    {
        use embassy_stm32::xspi::*;
        bind_peri_pin!(XSPI2, p, PN0 => DQS0Pin);
        bind_peri_pin!(XSPI2, p, PN1 => NCSPin);
        bind_peri_pin!(XSPI2, p, PN6 => CLKPin);
        bind_peri_pin!(XSPI2, p, PN2 => D0Pin);
        bind_peri_pin!(XSPI2, p, PN3 => D1Pin);
        bind_peri_pin!(XSPI2, p, PN4 => D2Pin);
        bind_peri_pin!(XSPI2, p, PN5 => D3Pin);
        bind_peri_pin!(XSPI2, p, PN8 => D4Pin);
        bind_peri_pin!(XSPI2, p, PN9 => D5Pin);
        bind_peri_pin!(XSPI2, p, PN10 => D6Pin);
        bind_peri_pin!(XSPI2, p, PN11 => D7Pin);
    }

    let ltdc = init_ltdc(p.LTDC);
    let backlight = Output::new(p.PG15, Level::High, Speed::Low);
    let enable = Output::new(p.PE15, Level::High, Speed::Low);

    init_xspi();

    (ltdc, backlight, enable)
}

fn init_xspi() {
    use embassy_stm32::pac as pac;

    pac::XSPI2.cr().modify(|w| { w.set_en(false); }); // Disable it so we can set it up

    init_xspi_111(); // Put it into 111 mode
    //init_discovery_board_flash(Fmode::B_0X0); // Indirect writes, so we can set up octospi

    init_discovery_board_flash(Fmode::B_0X3); // Memory-mapped mode

    pac::XSPI2.cr().modify(|w| w.set_en(true)); // And rock and roll!
    while pac::XSPI2.sr().read().busy() {} // Wait for clocks to figure it out

    // Now we want to write some registers. First send WREN:

}

fn init_discovery_board_flash(fmode: Fmode) {
    use embassy_stm32::pac as pac;
    use embassy_stm32::pac::xspi::vals::*;

    // Actual chip setup for the discovery board flash
    pac::XSPI2.dcr1().modify(|w| {
        w.set_devsize(26); // 128 megs is 2^27 bytes, which is 2^(thisreg + 1)
        w.set_mtyp(Mtyp::B_0X1); // Otherwise known as Macronix
        w.set_csht(Csht::from_bits(2)); // How long does CS stay high, which isn't really needed but cubemx specifies it
        w.set_frck(false); // Weirdly required. The chip _really_ doesn't like a free-running clock
        w.set_ckmode(Ckmode::from_bits(0)); // "Low"
    });

    pac::XSPI2.cr().modify(|w| {
        w.set_fthres(Fthres::from_bits(4)); // FIFO threshold
        w.set_cssel(Cssel::B_0X0); // NCS1, which is PN1 today
        w.set_fmode(fmode);
    });

    pac::XSPI2.tcr().modify(|w| w.set_dcyc(8)); // 8 dummy cycles
}

fn init_xspi_111() {
    use embassy_stm32::pac as pac;
    use embassy_stm32::pac::xspi::vals::*;

    // Set up the CCR for 1-1-1 mode temporarily
    pac::XSPI2.ccr().modify(|w| {
        w.set_imode(CcrImode::B_0X1);
        w.set_admode(CcrAdmode::B_0X1);
        w.set_dmode(CcrDmode::B_0X1);

        w.set_isize(CcrIsize::B_0X0);
        w.set_adsize(CcrAdsize::B_0X3);
    });

    pac::XSPI2.ir().write(|r| r.set_instruction(0x0c));
}

fn init_xspi_111_cfg(command: Option<u8>, address: Option<u16>, data: Option<u8>) {
    use embassy_stm32::pac as pac;
    use embassy_stm32::pac::xspi::vals::*;

    // Set up the WCCR to send this command
    pac::XSPI2.wccr().modify(|w| {
        w.set_imode(WccrImode::B_0X1);
        w.set_admode(WccrAdmode::B_0X1);
        w.set_dmode(WccrDmode::B_0X1);

        w.set_isize(WccrIsize::B_0X0);
        w.set_adsize(WccrAdsize::B_0X3);
    });

    pac::XSPI2.ir().write(|r| r.set_instruction(0x0c));
}

fn init_ltdc(ltdc: Peri<LTDC>) -> Ltdc<LTDC> {
    use embassy_stm32::ltdc::*;
    let mut ltdc = Ltdc::new(ltdc);
    ltdc.init(&LtdcConfiguration {
        h_sync: 8,
        h_back_porch: 7,
        active_width: 640,
        h_front_porch: 6,
        v_sync: 4,
        v_back_porch: 2,
        active_height: 480,
        v_front_porch: 2,
        h_sync_polarity: PolarityActive::ActiveLow,
        v_sync_polarity: PolarityActive::ActiveLow,
        data_enable_polarity: PolarityActive::ActiveLow,
        pixel_clock_polarity: PolarityEdge::RisingEdge,
    });
    ltdc
}
