use embassy_stm32::pac as pac;
use embassy_stm32::pac::xspi::vals::*;
use embassy_stm32::pac::xspi::Xspi;
use crate::phase::Phase;

#[derive(Copy, Clone)]
pub enum CommandType { Read, Write }

#[derive(Copy, Clone)]
pub struct Command {
    pub instr: Phase,
    pub addr: Phase,
    pub dummy: u8,
    pub data: Phase,
    pub dqse: bool
}

impl Command {
    fn reconfigure<F: Fn(Xspi)>(&self, xspi: Xspi, func: F) {
        // Disable the XSPI so we can set it up
        xspi.cr().modify(|w| { w.set_en(false); });

        func(xspi);

        // Everything is ready, so re-enable xspi:
        xspi.cr().modify(|w| w.set_en(true));
        while xspi.sr().read().busy() {} // Wait for it to come back up
    }

    fn configure(&self, xspi: Xspi, command_type: CommandType) {
        xspi.tcr().modify(|w| w.set_dcyc(self.dummy)); // Set dummy cycles

        // Set the mode
        xspi.cr().modify(|w| w.set_fmode(
            match command_type {
                CommandType::Read => Fmode::B_0X1,
                CommandType::Write => Fmode::B_0X0
            }
        ));

        self.setup_ccr(xspi);

        xspi.dlr().write(|r| r.set_dl(self.data.into()));
    }

    fn setup_ccr(&self, xspi: Xspi) {
        xspi.ccr().write(|w| {
            w.set_imode(self.instr.into());
            w.set_isize(self.instr.into());
            w.set_idtr(self.instr.into());

            w.set_admode(self.addr.into());
            w.set_adsize(self.addr.into());
            w.set_addtr(self.addr.into());

            w.set_dmode(self.data.into());
            w.set_ddtr(self.data.into());

            w.set_dqse(self.dqse);
        });
    }

    pub fn read(&self, xspi: Xspi, command: u32, addr: Option<u32>) -> u32 {
        self.reconfigure(xspi, |x| self.configure(x, CommandType::Read));

        xspi.ir().write(|r| r.set_instruction(command)); // Set the instruction

        if let Some(addr) = addr {
            xspi.ar().write(|r| r.set_address(addr as u32));
        }
        while !xspi.sr().read().tcf() {}
        xspi.dr().read().data()
    }

    pub fn write(&self, xspi: Xspi, command: u32, addr: Option<u32>, data: Option<u32>) {
        self.reconfigure(xspi, |x| self.configure(x, CommandType::Write));

        xspi.ir().write(|r| r.set_instruction(command)); // Set the instruction

        if let Some(addr) = addr {
            xspi.ar().write(|r| r.set_address(addr));
        }
        if let Some(data) = data {
            xspi.dr().write(|r| r.set_data(data));
        }
        while !xspi.sr().read().tcf() {}
    }
}

/// Setup flags specific to the MX66UW, for any mode:
pub fn setup_mx66() {
    // Actual chip setup for the discovery board flash
    pac::XSPI2.dcr1().modify(|w| {
        w.set_devsize(26); // 128 megs is 2^27 bytes, which is 2^(thisreg + 1)
        w.set_mtyp(Mtyp::B_0X0); // Otherwise known as Macronix
        w.set_csht(Csht::from_bits(2)); // How long does CS stay high, which isn't really needed but cubemx specifies it
        w.set_frck(false); // Weirdly required. The chip _really_ doesn't like a free-running clock
        w.set_ckmode(Ckmode::from_bits(0)); // "Low"
    });

    pac::XSPI2.cr().modify(|w| {
        w.set_fthres(Fthres::B_0X3F); // FIFO threshold
        w.set_cssel(Cssel::B_0X0); // NCS1, which is PN1 today
    });
}

pub fn engage_flash_mmap() {
    engage_mmap(0x0c, 1, 0, 1, 3, 8, 1)
}

pub fn engage_mmap(instr: u32, imode: u8, isize: u8, admode: u8, adsize: u8, dummy: u8, dmode: u8) {
    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    pac::XSPI2.tcr().modify(|w| w.set_dcyc(dummy));

    // Enter mmap mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X3));

    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::from_bits(imode));
        w.set_isize(CcrIsize::from_bits(isize));
        w.set_admode(CcrAdmode::from_bits(admode));
        w.set_adsize(CcrAdsize::from_bits(adsize));
        w.set_dmode(CcrDmode::from_bits(dmode));
    });

    pac::XSPI2.ir().write(|r| r.set_instruction(instr)); // Set the instruction

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up
}

///////////////////////////////////////////////////////////////////////////////////////////

/// Setup flags specific to the MX66UW, for any mode:
pub fn setup_aps256() {
    // Actual chip setup for the discovery board psram
    pac::XSPI1.dcr1().modify(|w| {
        w.set_devsize(24); // 32 megs is 2^25 bytes, which is 2^(thisreg + 1)
        w.set_mtyp(Mtyp::from_bits(0b110)); // Otherwise known as AP Memory
        w.set_csht(Csht::from_bits(5)); // How long does CS stay high between transactions
        w.set_frck(false); // Weirdly required. The chip _really_ doesn't like a free-running clock
        w.set_ckmode(Ckmode::from_bits(0)); // "Low"
    });

    pac::XSPI1.dcr2().write(|r| r.set_wrapsize(Wrapsize::B_0X3)); // Wrap at 32 bytes
    pac::XSPI1.dcr3().write(|r| r.set_csbound(Csbound::from_bits(11))); // Chip select bound at 8 kbytes

    pac::XSPI1.cr().modify(|w| {
        w.set_fthres(Fthres::B_0X1); // FIFO threshold
        w.set_cssel(Cssel::B_0X0); // NCS1, which is PO0 today
    });
}

pub fn engage_psram_mmap() {
    // Disable XSPI1 so we can set it up
    pac::XSPI1.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    // This is very peculiar. The datasheet claims 5 cyc for reads and 3 for writes, but their
    // diagrams also show a0 being one of the dummy cycles (?) and experimentally, 4 for each
    // is the only thing that works correctly (?!)
    pac::XSPI1.tcr().modify(|w| w.set_dcyc(4));
    pac::XSPI1.wtcr().modify(|w| w.set_dcyc(4));


    // Enter mmap mode
    pac::XSPI1.cr().modify(|w| w.set_fmode(Fmode::B_0X3));

    // Setup read command
    pac::XSPI1.ccr().write(|w| {
        w.set_imode(CcrImode::from_bits(4)); // 8 lines
        w.set_isize(CcrIsize::from_bits(0)); // one byte
        w.set_idtr(false); // single data rate for the instr, weirdly

        w.set_admode(CcrAdmode::from_bits(4)); // 8 lines
        w.set_adsize(CcrAdsize::from_bits(3)); // 4 bytes
        w.set_addtr(true); // dtr for address

        w.set_dmode(CcrDmode::from_bits(4)); // 8 lines, default at power up
        w.set_ddtr(true); // dtr for data

        w.set_dqse(true);
    });

    // Setup write command
    pac::XSPI1.wccr().write(|w| {
        w.set_imode(WccrImode::from_bits(4)); // 8 lines
        w.set_isize(WccrIsize::from_bits(0)); // one byte
        w.set_idtr(false); // single data rate for the instr, weirdly

        w.set_admode(WccrAdmode::from_bits(4)); // 8 lines
        w.set_adsize(WccrAdsize::from_bits(3)); // 4 bytes
        w.set_addtr(true); // dtr for address

        w.set_dmode(WccrDmode::from_bits(4)); // 8 lines, default at power up
        w.set_ddtr(true); // dtr for data

        w.set_dqse(true);
    });

    pac::XSPI1.ir().write(|r| r.set_instruction(0x20)); // Set the read instruction
    pac::XSPI1.wir().write(|r| r.set_instruction(0xa0)); // Set the write instruction

    // Everything is ready, so re-enable xspi1:
    pac::XSPI1.cr().modify(|w| w.set_en(true));
    while pac::XSPI1.sr().read().busy() {} // Wait for it to come up
}

pub fn psram_read_register(addr: u8) -> u32 {
    // Disable XSPI1 so we can set it up
    pac::XSPI1.cr().modify(|w| { w.set_en(false); });

    pac::XSPI1.tcr().modify(|w| w.set_dcyc(4));

    // Enter indirect read mode
    pac::XSPI1.cr().modify(|w| w.set_fmode(Fmode::B_0X1));

    // Setup read command
    pac::XSPI1.ccr().write(|w| {
        w.set_imode(CcrImode::from_bits(4)); // 8 lines
        w.set_isize(CcrIsize::from_bits(0)); // one byte
        w.set_idtr(false); // single data rate for the instr, weirdly

        w.set_admode(CcrAdmode::from_bits(4)); // 8 lines
        w.set_adsize(CcrAdsize::from_bits(3)); // 4 bytes
        w.set_addtr(true); // dtr for address

        w.set_dmode(CcrDmode::from_bits(4)); // 8 lines, default at power up
        w.set_ddtr(true); // dtr for data

        w.set_dqse(true);
    });
    pac::XSPI1.dlr().write(|r| r.set_dl(1));

    // Everything is ready, so re-enable xspi1:
    pac::XSPI1.cr().modify(|w| w.set_en(true));
    while pac::XSPI1.sr().read().busy() {} // Wait for it to come up

    pac::XSPI1.ir().write(|r| r.set_instruction(0x40)); // Set the read instruction
    pac::XSPI1.ar().write(|r| r.set_address(addr as u32));
    while pac::XSPI1.sr().read().busy() {}
    pac::XSPI1.dr().read().data()
}

pub fn psram_write_register(addr: u8, val: u8) -> u32 {
    // Disable XSPI1 so we can set it up
    pac::XSPI1.cr().modify(|w| { w.set_en(false); });

    pac::XSPI1.tcr().modify(|w| w.set_dcyc(5));

    // Enter indirect write mode
    pac::XSPI1.cr().modify(|w| w.set_fmode(Fmode::B_0X0));

    // Setup read command
    pac::XSPI1.ccr().write(|w| {
        w.set_imode(CcrImode::from_bits(4)); // 8 lines
        w.set_isize(CcrIsize::from_bits(0)); // one byte
        w.set_idtr(false); // single data rate for the instr, weirdly

        w.set_admode(CcrAdmode::from_bits(4)); // 8 lines
        w.set_adsize(CcrAdsize::from_bits(3)); // 4 bytes
        w.set_addtr(true); // dtr for address

        w.set_dmode(CcrDmode::from_bits(4)); // 8 lines, default at power up
        w.set_ddtr(true); // dtr for data

        w.set_dqse(true);
    });
    pac::XSPI1.dlr().write(|r| r.set_dl(0));

    // Everything is ready, so re-enable xspi1:
    pac::XSPI1.cr().modify(|w| w.set_en(true));
    while pac::XSPI1.sr().read().busy() {} // Wait for it to come up

    pac::XSPI1.ir().write(|r| r.set_instruction(0xc0)); // Set to write register
    pac::XSPI1.ar().write(|r| r.set_address(addr as u32));
    pac::XSPI1.dr().write(|r| r.set_data(val as u32));
    while pac::XSPI1.sr().read().busy() {}
    pac::XSPI1.dr().read().data()
}

pub fn psram_cmd() -> Command {
    Command {
        instr: Phase::Octal(1, false),
        addr: Phase::Octal(4, true),
        dummy: 0,
        data: Phase::Octal(2, true),
        dqse: true,
    }
}
