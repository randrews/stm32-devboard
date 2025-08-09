use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU16, Ordering};
use embassy_stm32::pac::{DMA2D, LTDC};
use embassy_stm32::pac::dma2d::vals::{CrStart, Mode, OpfccrCm};

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;
const STRIDE: usize = WIDTH;

pub struct Framebuffer {
    buf: [AtomicU16; STRIDE * HEIGHT],
}

impl Framebuffer {
    pub const fn new() -> Self {
        Self {
            // Safety: AtomicU16s are defined for every bit pattern, this is just an
            // entirely-black framebuffer
            buf: unsafe { MaybeUninit::zeroed().assume_init() },
        }
    }

    pub fn put_pixel(&self, x: usize, y: usize, color: u16) {
        self.buf[x + y * STRIDE].store(color, Ordering::Relaxed)
    }

    pub fn clear(&self, color: u16) {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                self.put_pixel(x, y, color)
            }
        }
    }

    pub fn display(&self) {
        LTDC.layer(0).cfbar().write(|w| w.set_cfbadd(&raw const self.buf as u32));
        LTDC.srcr().modify(|w| w.set_vbr(embassy_stm32::pac::ltdc::vals::Vbr::RELOAD));
    }

    pub fn base_addr(&self) -> u32 {
        &raw const self.buf as u32
    }

    pub const fn row_length() -> u32 {
        (STRIDE * 2) as u32
    }

    pub fn circle(&self, center_x: usize, center_y: usize, radius: usize, color: u16) {
        for p in line_drawing::BresenhamCircle::new(center_x as i32, center_y as i32, radius as i32) {
            self.put_pixel(p.0 as usize, p.1 as usize, color)
        }
    }
}

// All the DMA2D stuff
impl Framebuffer {
    /// Spinlock until the DMA2D is finished. Don't call this for _huge_ things
    /// but for small things it's probably faster than the overhead from a channel / interrupt
    pub fn wait() {
        // Chrom-Art will clear the start flag when it's done and of course we won't
        // set it unless we're starting, so, we can just spin until it's clear
        while DMA2D.cr().read().start() == CrStart::START { /* nop */ }
    }

    /// Fills a rectangle with a given rgb565 color
    pub fn fill_rect(&self, left: u32, top: u32, width: u16, height: u16, color: u16) {
        Self::wait(); // Wait for the previous run to finish
        let [h, l] = color.to_be_bytes();
        // For whatever reason NL and PL must be u16s?

        DMA2D.opfccr().write(|r| r.set_cm(OpfccrCm::RGB565)); // Set output color mode
        DMA2D.ocolr().write(|r| { // Set output color
            // The PAC assumes we're in RGBA8888, but we're not. The RGB565 data is split between
            // the green and blue bytes:
            r.set_color(color as u32);
            //r.set_green(h); // rrrrr_ggg
            //r.set_blue(l); // ggg_bbbbb
        });
        DMA2D.omar().write(|r| r.set_ma(self.base_addr() + top * Self::row_length() + 2 * left)); // To where are we writing?
        DMA2D.oor().write(|r| r.set_lo(WIDTH as u16 - width)); // Stride length at the end of a row, number of _pixels_ in a row minus the width of the rect
        DMA2D.nlr().write(|r| { // How large a region?
            r.set_pl(width);
            r.set_nl(height);
        });
        DMA2D.cr().write(|r| {
            r.set_mode(Mode::REGISTER_TO_MEMORY);
            r.set_start(CrStart::START)
        });
    }
}