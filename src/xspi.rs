use defmt::info;
use embassy_stm32::pac as pac;
use embassy_stm32::pac::xspi::vals::*;
use embassy_stm32::pac::xspi::vals::Msel::B_0X0;

/// Send an instruction with optional address and dummy cycles , and read `bytes`
/// bytes back. `bytes` must be between 1 and 4, because this is just a utility
/// for reading status / config registers and the like. `addr_len` is either 3 or 4
pub fn read_word(instr: u32, addr: Option<u32>, addr_len: Option<u8>, dummy: Option<u8>, bytes: u32) -> u32 {
    let addr_len = match addr_len {
        Some(4) => CcrAdsize::B_0X3,
        _ => CcrAdsize::B_0X2
    };

    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    if let Some(dummy) = dummy {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(dummy))
    } else {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(0))
    }

    // Enter indirect read mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X1));

    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::B_0X1); // 8-bit instr over one line
        w.set_isize(CcrIsize::B_0X0);

        w.set_dmode(CcrDmode::B_0X1); // One data line back

        if addr.is_some() { // If there's an address, send it on one line and set the length
            w.set_admode(CcrAdmode::B_0X1);
            w.set_adsize(addr_len);
        } else {
            w.set_admode(CcrAdmode::B_0X0);
        }
    });

    // Set the dlr
    pac::XSPI2.dlr().write(|r| r.set_dl(bytes.clamp(1, 4) - 1));

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up

    pac::XSPI2.ir().write(|r| r.set_instruction(instr)); // Set the instruction first, always

    // If we also have an addr, then we send it. If not then sending the instr triggered the message
    if let Some(addr) = addr {
        pac::XSPI2.ar().write(|r| r.set_address(addr))
    }

    let val = pac::XSPI2.dr().read().data();
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true)); // Clear tcf

    match bytes.clamp(1, 4) {
        1 => val & 0xff,
        2 => val & 0xffff,
        3 => val & 0xffffff,
        _ => val,
    }
}

/// Send an instruction with optional address and dummy cycles
pub fn write_word(instr: u8, addr: Option<u32>, addr_len: Option<u8>, dummy: Option<u8>, data: Option<u32>, data_len: u32) {
    let addr_len = match addr_len {
        Some(4) => WccrAdsize::B_0X3,
        _ => WccrAdsize::B_0X2
    };

    let dmode = if data.is_some() {
        WccrDmode::B_0X1
    } else {
        WccrDmode::B_0X0
    };

    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    if let Some(dummy) = dummy {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(dummy))
    } else {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(0))
    }

    // Enter indirect write mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X0));

    pac::XSPI2.wccr().write(|w| {
        w.set_imode(WccrImode::B_0X1); // 8-bit instr over one line
        w.set_isize(WccrIsize::B_0X0);

        w.set_dmode(dmode);

        if addr.is_some() { // If there's an address, send it on one line and set the length
            w.set_admode(WccrAdmode::B_0X1);
            w.set_adsize(addr_len);
        } else {
            w.set_admode(WccrAdmode::B_0X0);
        }
    });

    // Set the dlr
    pac::XSPI2.dlr().write(|r| r.set_dl(data_len.clamp(0, 4)));

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up

    pac::XSPI2.ir().write(|r| r.set_instruction(instr as u32)); // Set the instruction first, always

    // If we also have an addr, then we send it. If not then sending the instr triggered the message
    if let Some(addr) = addr {
        pac::XSPI2.ar().write(|r| r.set_address(addr))
    }

    //while !pac::XSPI2.sr().read().tcf() {} // Wait for tcf
    while pac::XSPI2.sr().read().busy() {}
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true)); // Clear tcf
}

/// Setup flags specific to the MX66UW, for any mode:
pub fn setup_mx66() {
    //pac::XSPI2.cr().modify(|w| { w.set_en(false); }); // Disable it so we can set it up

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

    //pac::XSPI2.cr().modify(|w| w.set_en(true)); // And rock and roll!
    //while pac::XSPI2.sr().read().busy() {} // Wait for clocks to figure it out
}

pub fn rdsr() -> u32 {
    read_word(0x05, None, None, None, 1)
}

pub fn rdcr() -> u32 {
    read_word(0x15, None, None, None, 1)
}

pub fn rdsrq() -> u32 {
    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Enter indirect read mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X1));
    pac::XSPI2.tcr().write(|r| r.set_dcyc(0));
    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::B_0X3);
        w.set_isize(CcrIsize::B_0X0);
        w.set_admode(CcrAdmode::B_0X0);
        w.set_dmode(CcrDmode::B_0X3);
    });

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up
    pac::XSPI2.dlr().write(|r| r.set_dl(0));
    pac::XSPI2.ir().write(|r| r.set_instruction(0x05)); // Set the instruction first, always

    let val = pac::XSPI2.dr().read().data();
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true)); // Clear tcf
    val & 0xff
}

pub fn rdcrq() -> u32 {
    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Enter indirect read mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X1));
    pac::XSPI2.tcr().write(|r| r.set_dcyc(0));
    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::B_0X3);
        w.set_isize(CcrIsize::B_0X0);
        w.set_admode(CcrAdmode::B_0X0);
        w.set_dmode(CcrDmode::B_0X3);
    });

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up
    pac::XSPI2.dlr().write(|r| r.set_dl(0));
    pac::XSPI2.ir().write(|r| r.set_instruction(0x15)); // Set the instruction first, always

    let val = pac::XSPI2.dr().read().data();
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true)); // Clear tcf
    val & 0xff
}

pub fn xspi_read(addr: u32) -> u32 {
    read_word(0x3, Some(addr), Some(3), None, 4)
}

pub fn wren() {
    write_word(0x6, None, None, None, None, 0)
}

pub fn rdcfg2() -> u32 {
    read_word(0x71, None, None, None, 1)
}

pub fn wrcfg2(value: u8) {
    write_word(0x72, Some(0), Some(4), None, Some(value as u32), 1);
}

pub fn eqio() {
    write_word(0x35, None, None, None, None, 0)
}

pub fn wrsr(new_sr: u8) {
    write_word(0x01, None, None, None, Some(new_sr as u32), 1)
}

pub fn xspi_read_quad(addr: u32) -> u32 {
    read_word_quad(0x6b, Some(addr), Some(3), Some(8), 4)
}

/// Send an instruction with optional address and dummy cycles , and read `bytes`
/// bytes back. `bytes` must be between 1 and 4, because this is just a utility
/// for reading status / config registers and the like. `addr_len` is either 3 or 4
pub fn read_word_quad(instr: u8, addr: Option<u32>, addr_len: Option<u8>, dummy: Option<u8>, bytes: u32) -> u32 {
    let addr_len = match addr_len {
        Some(4) => CcrAdsize::B_0X3,
        _ => CcrAdsize::B_0X2
    };

    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    if let Some(dummy) = dummy {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(dummy))
    } else {
        pac::XSPI2.tcr().modify(|w| w.set_dcyc(0))
    }

    // Enter indirect read mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X1));

    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::B_0X1);
        w.set_isize(CcrIsize::B_0X0);

        w.set_dmode(CcrDmode::B_0X3);

        if addr.is_some() { // If there's an address, send it on four lines and set the length
            w.set_admode(CcrAdmode::B_0X1);
            w.set_adsize(addr_len);
        } else {
            w.set_admode(CcrAdmode::B_0X0);
        }
    });

    // Set the dlr
    pac::XSPI2.dlr().write(|r| r.set_dl(bytes.clamp(1, 4) - 1));

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up

    pac::XSPI2.ir().write(|r| r.set_instruction(instr as u32)); // Set the instruction first, always

    // If we also have an addr, then we send it. If not then sending the instr triggered the message
    if let Some(addr) = addr {
        pac::XSPI2.ar().write(|r| r.set_address(addr))
    }

    let val = pac::XSPI2.dr().read().data();
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true)); // Clear tcf

    match bytes.clamp(1, 4) {
        1 => val & 0xff,
        2 => val & 0xffff,
        3 => val & 0xffffff,
        _ => val,
    }
}

pub fn engage_qspi_mmap() {
    engage_mmap(0x6c, 1, 0, 1, 3, 4, 3)
}

pub fn engage_spi_mmap() {
    engage_mmap(0x0c, 1, 0, 1, 3, 8, 1)
}

pub fn engage_ospi_mmap() {
    //send_cmd(0x6699, 4, 1);
    //send_cmd(0x9966, 4, 1);
    engage_mmap(0xec13, 4, 1, 4, 4, 8, 4)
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

pub fn send_cmd(instr: u32, imode: u8, isize: u8) {
    // Disable XSPI2 so we can set it up
    pac::XSPI2.cr().modify(|w| { w.set_en(false); });

    // Set dummy cycles if we want some
    pac::XSPI2.tcr().modify(|w| w.set_dcyc(0));

    // Enter indirect write mode
    pac::XSPI2.cr().modify(|w| w.set_fmode(Fmode::B_0X0));

    pac::XSPI2.ccr().write(|w| {
        w.set_imode(CcrImode::from_bits(imode));
        w.set_isize(CcrIsize::from_bits(isize));
        w.set_admode(CcrAdmode::from_bits(0));
        w.set_dmode(CcrDmode::from_bits(0));
    });

    // Everything is ready, so re-enable xspi2:
    pac::XSPI2.cr().modify(|w| w.set_en(true));
    while pac::XSPI2.sr().read().busy() {} // Wait for it to come up

    pac::XSPI2.ir().write(|r| r.set_instruction(instr)); // Set the instruction
    while !pac::XSPI2.sr().read().tcf() {}
    pac::XSPI2.fcr().write(|r| r.set_ctcf(true))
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
    pac::XSPI1.dcr3().write(|r| r.set_csbound(Csbound::from_bits(13))); // Chip select bound at 8 kbytes

    pac::XSPI1.cr().modify(|w| {
        w.set_fthres(Fthres::B_0X0); // FIFO threshold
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

    pac::XSPI1.ir().write(|r| r.set_instruction(0x00)); // Set the read instruction
    pac::XSPI1.wir().write(|r| r.set_instruction(0x80)); // Set the write instruction

    // Everything is ready, so re-enable xspi1:
    pac::XSPI1.cr().modify(|w| w.set_en(true));
    while pac::XSPI1.sr().read().busy() {} // Wait for it to come up
}