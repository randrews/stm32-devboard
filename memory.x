MEMORY
{
    FLASH : ORIGIN = 0x08000000, LENGTH =   64K /* BANK_1 */
    RAM   : ORIGIN = 0x24000000, LENGTH =  256K /* SRAM1 + SRAM2 + SRAM3 + SRAM4 */
    XSPIFLASH : ORIGIN = 0x70000000, LENGTH = 128M /* spi flash on xspi2 */
    XSPIRAM : ORIGIN = 0x90000000, LENGTH = 32M /* octospi psram on xspi1 */
}

SECTIONS
{
  .axisram (NOLOAD) : ALIGN(8) {
    *(.axisram .axisram.*);
    . = ALIGN(8);
  } > RAM

  .xspiram (NOLOAD) : ALIGN(8) {
    *(.xspiram .xspiram.*);
    . = ALIGN(8);
  } > XSPIRAM

  .xspiflash : ALIGN(8) {
    *(.xspiflash .xspiflash.*);
    . = ALIGN(8);
  } > XSPIFLASH
}