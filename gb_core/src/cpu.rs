

const FLAG_Z:    u8 = 1 << 7;   /* Zero */
const FLAG_N:    u8 = 1 << 6;   /*  */
const FLAG_H:    u8 = 1 << 5;
const FLAG_C:    u8 = 1 << 4;
const FLAG_MASK: u8 = 0xF0;

enum R8  = {
    B = 0, 
    C = 1, 
    D = 2, 
    E = 3, 
    H = 4, 
    L = 5, 
    HL_MEM = 6, 
    A = 7
};

impl TryFrom<u8> for R8 {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b111 {
            0b000 => Ok(Self::B),
            0b001 => Ok(Self::C),
            0b010 => Ok(Self::D),
            0b011 => Ok(Self::E),
            0b100 => Ok(Self::H),
            0b101 => Ok(Self::L),
            0b110 => Ok(Self::HL_MEM),
            0b111 => Ok(Self::A),
            other => Err(other),
        }
    }
}

enum R16 = {
    BC = 0, 
    DE = 1, 
    HL = 2,
    SP = 3
};

impl TryFrom<u8> for R16 {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b11 {
            0b00 => Ok(R16::BC);
            0b01 => Ok(R16::DE);
            0b10 => Ok(R16::HL);
            0b11 => Ok(R16::SP);
            other=> Err(other);
        }
    }
}

/**
 *  R16Stack is used for POP r16 and PUSH r16 instructions
 */
enum R16Stk = {
    BC = 0, 
    DE = 1, 
    HL = 2,
    AF = 3
};

impl TryFrom<u8> for R16Stk {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b11 {
            0b00 => Ok(R16Stk::BC);
            0b01 => Ok(R16Stk::DE);
            0b10 => Ok(R16Stk::HL);
            0b11 => Ok(R16Stk::AF);
            other=> Err(other);
        }
    }
}


pub struct CPU {
    i: u16,             // address bus
    acc: u8,            // accumulator  A
    f:u8,               // flag register: [Z, N, H, C, 0, 0, 0, 0]         
    pc: u16,            // program counter
    sp: u16,            // stack pointer
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    l: u8,
    h: u8,
    prefix: bool,       // prefix opcode
    ime: bool,          // interrupt master enabled flag
    ime_el_delay: bool, // activates ime after the next instruction
}

impl CPU {
    pub fn new() -> Self {
        Self {
            i: 0u16,
            acc: 0u8, 
            f: 0u8, 
            pc: 0u16,
            sp: 0u16,
            b: 0u8,
            c: 0u8,
            d: 0u8,
            e: 0u8,
            l: 0u8,
            h: 0u8,
            prefix: false,
            ime: true,
            ime_el_delay: false,
        }
    }

    /* Matches instruction to function */
    pub fn instruction_set(&mut self, instruction: u8) {
        if self.prefix {
            self.bit_inst(instruction);
            self.prefix = false;
        } 
        else if (instruction < 0o100 && matches!(instruction % 8, 2|6))
            || (instruction >= 0o100 && instruction < 0o200 && instruction != 0o167)
            || matches!(instruction, 0o340|0o342|0o352|0o360|0o362|0o372) {
            self.load_8bit(instruction);
        }
        else if (instruction < 0o100 && matches!(instruction % 8, 4|5))
            || matches!(instruction, 0o47|0o57|0o67|0o77)
            || (instruction >= 0o200 && instruction < 0o300)
            || (instruction >= 0o300 && instruction % 8 == 6) {
            self.alu_8bit(instruction);
        } 
        else if matches!(instruction, 0o0|0o20|0o166|0o313|0o363|0o373) {
            self.misc_control(instruction);
        } 
        else if matches!(instruction, 0o01|0o10|0o21|0o41|0o61
                                        |0o301|0o305|0o321|0o325|0o341
                                        |0o345|0o361|0o365|0o370|0o371) {
            self.load_16bit(instruction);
        } 
        else if matches!(instruction, 0o11|0o33|0o55|0o77|0o350)
            || (instruction < 0o100 && instruction % 8 == 3) {
            self.alu_16bit(instruction);
        } 
        else if (matches!(instruction, 0o30|0o40|0o50|0o60|0o70|0o303|0o311|0o315|0o331|0o351))
            || (instruction >= 0o300 && instruction < 0o340 && matches!(instruction % 8, 0|2|4|7))
            || (instruction >= 0o300 && instruction % 8 == 7) {
            self.jump_calls(instruction);
        }

    }


    /**********************************************
     *                                            *
     *              HELPER FUNCTIONS              *
     *                                            *
     **********************************************/


    #[inline]
    fn get_high(value: u16) -> u8 {
        return ((value & 0xFF00) >> 8) as u8;
    }

    #[inline]
    fn get_low(value: u16) -> u8 {
        return (value & 0x00FF) as u8;
    }

    #[inline]
    fn overflow_bit3_u8(a: u8, b: u8) -> bool {
        return (a & 0x0F) + (b & 0x0F) > 0x0F;
    }

    #[inline]
    fn overflow_bit7_u16(a: u16, b: u16) -> bool {
        return (a & 0x00FF) + (b & 0x00FF) > 0x00FF;
    }

    #[inline]
    fn overflow_bit11_u16(a: u16, b: u16) -> bool {
        return (a & 0x0FFF) + (b & 0x0FFF) > 0x0FFF;
    }

    #[inline]
    fn set_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f |= flags & 0xF0;
    }

    #[inline]
    fn set_flags_on_cond(&mut self, flags:u8, cond: bool) {
        if cond {
            self.set_flags(flags);
        } else {
            self.clear_flags(flags);
        }
    }

    #[inline]
    fn clear_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f &= !flags;
    }

    #[inline]
    fn get_flag(&mut self, flag: u8) -> u8 {
        debug_assert!(flag & !FLAG_MASK == 0, "Invalid bits used in flags: {flag:#04x}");
        if self.f & flag != 0 {
            return 1u8;
        }
        return 0u8;
    }

    #[inline]
    fn set_r8(&mut self, r8: u8, byte: u8) {
        let r = R8::try_from(r8).expect("Register r8 not valid.");
        debug_assert!(r != R8::HL_MEM, "Use function set_hl_mem() in this case.");
        match r {
            R8::B => {self.b = byte;}
            R8::C => {self.c = byte;}
            R8::D => {self.d = byte;}
            R8::E => {self.e = byte;}
            R8::H => {self.h = byte;}
            R8::L => {self.l = byte;}
            R8::A => {self.acc = byte;}
            _ => {}
        }
    }

    #[inline]
    fn get_r8(&mut self, r8: u8) -> u8 {
        let r = R8::try_from(r8).expect("Register r8 not valid.");
        debug_assert!(r != R8::HL_MEM, "Use function get_hl_mem() in this case.");
        match r {
            R8::B => {return self.b;}
            R8::C => {return self.c;}
            R8::D => {return self.d;}
            R8::E => {return self.e;}
            R8::L => {return self.l;}
            R8::H => {return self.h;}
            R8::A => {return self.acc;}
            _ => {return 0;}
        }
    }

    #[inline]
    fn set_r16(&mut self, r16: u8, value:u16) {
        let r = R16::try_from(r16).expect("Register code not valid.");
        match r {
            R16::BC => {self.set_bc(value);}
            R16::DE => {self.set_de(value);}
            R16::HL => {self.set_hl(value);}
            R16::SP => {self.sp = value;}
        }
    }

    #[inline]
    fn get_r16(&mut self, r16: u8) -> u16 {
        let r = R16::try_from(r16).expect("Register code not valid.");
        match r {
            R16::BC => {return self.get_bc();}
            R16::DE => {return self.get_de();}
            R16::HL => {return self.get_hl();}
            R16::SP => {return self.sp;}
        }
    }

    #[inline]
    fn get_bc(&mut self) -> u16 {
        return ((self.b as u16) << 8) | (self.c as u16);
    }

    #[inline]
    fn set_bc(&mut self, value: u16) {
        self.b = self.get_high(value);
        self.c = self.get_low(value);
    }

    #[inline]
    fn get_de(&mut self) -> u16 {
        return ((self.d as u16) << 8) | (self.e as u16);
    }

    #[inline]
    fn set_de(&mut self, value: u16) {
        self.d = self.get_high(value);
        self.e = self.get_low(value);
    }

    #[inline]
    fn get_hl(&mut self) -> u16 {
        return ((self.h as u16) << 8) | (self.l as u16);
    }

    #[inline]
    fn set_hl(&mut self, value: u16) {
        self.h = self.get_high(value);
        self.l = self.get_low(value);
    }

    #[inline]
    fn get_hl_as_addr(&mut self, mem: &mut Memory) -> u8 {
        return mem.wram[self.get_hl() as usize];
    }


    /**********************************************
     *                                            *
     *         DIFFERENT TYPES OF OPCODES         *
     *                                            *
     **********************************************/


    pub fn misc_control(&mut self, instruction: u8, mem: &mut Memory) {
        match instruction {
            0u8 => println!("NOP instruction [NEEDS IMPLEMENTING]"),
            0o20u8 => println!("STOP instruction - CPU low power mode [NEEDS IMPLEMENTING]"),
            0o166u8 => println!("HALT instruction - Depends on pending interrupts! [NEEDS IMPLEMENTING]"),
            0o313u8 => self.prefix = true,
            0o363u8 => self.ime = false,
            0o373u8 => self.ime_el_delay = true,
            _ => println!("Misc/Control Opcode {} not recognised", instruction),
        }
        
    }

    pub fn jump_calls(&mut self, instruction: u8, mem: &mut Memory) {

    }
    pub fn load_8bit(&mut self, instruction: u8, mem: &mut Memory) {

    }
    pub fn load_16bit(&mut self, instruction: u8, mem: &mut Memory) {

    }
    pub fn alu_8bit(&mut self, instruction: u8, mem: &mut Memory) {

    }
    pub fn alu_16bit(&mut self, instruction: u8, mem: &mut Memory) {

    }
    pub fn bit_inst(&mut self, instruction: u8, mem: &mut Memory) {

    }


    /**********************************************
     *                                            *
     *         SPECIFIC OPCODE FUNCTIONS          *
     *                                            *
     **********************************************/


    /*******************
     * Misc & Controls *
     *******************/

    fn di(&mut self) {
        self.ime = false;
        self.ime_el_delay = false;
    }

    fn ei(&mut self) {
        self.ime_el_delay = true;
    }

    /* Study this Instruction */
    fn halt(&mut self) {
        println!("function HALT: Must be implemented!");
    }

    fn nop(&mut self) {
    }

    /* Study this Instruction */
    fn stop(&mut self) {
        println!("function STOP: Must be implemented!");
    }

    /* Study this Instruction */
    fn daa(&mut self) {
        println!("function DAA: Must be implemented!");
    }

    /**************
     * Jump Calls *
     **************/

    fn call_n16(&mut self, n16: u16, mem: &mut Memory) {
        let return_addr: u16 = self.pc;
        /* add to stack */
        self.sp = self.sp.wrapping_sub(1);
        mem.wram[self.sp as usize] = self.get_high(return_addr);
        self.sp = self.sp.wrapping_sub(1);
        mem.wram[self.sp as usize] = self.get_low(return_addr);

        self.pc = n16;
    }

    fn call_cc_n16(&mut self, n16: u16, cc: bool, mem: &mut Memory) {
        if cc {
            let return_addr: u16 = self.pc;
            /* add to stack */
            self.sp = self.sp.wrapping_sub(1);
            mem.wram[self.sp as usize] = self.get_high(return_addr);
            self.sp = self.sp.wrapping_sub(1);
            mem.wram[self.sp as usize] = self.get_low(return_addr);

            self.pc = n16;
        }
    }

    fn jp_n16(&mut self, n16: u16) {
        self.pc = n16;
    }

    fn jp_cc_n16(&mut self, cc: bool, n16: u16) {
        if cc {
            self.pc = n16;
        }
    }

    fn jp_hl(&mut self) {
        self.pc = self.get_hl();
    }
    
    fn jr_n16(&mut self, mem: &mut Memory) {
        let e8: i8 = mem.wram[self.pc as usize] as i8;
        self.pc = self.pc.wrapping_add(1);
        self.pc = self.pc.wrapping_add(e8 as i16 as u16);
    }

    fn jr_cc_n16(&mut self, cc: bool, mem: &mut Memory) {
        if cc {
            let e8: i8 = mem.wram[self.pc as usize] as i8;
            self.pc = self.pc.wrapping_add(1);
            self.pc = self.pc.wrapping_add(e8 as i16 as u16);
        }
    }

    fn ret(&mut self, mem: &mut Memory) {
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1);
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1);
        self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
    }

    fn ret_cc(&mut self, cc: bool, mem: &mut Memory) {
        if cc {
            let low_byte: u8 = mem.wram[self.sp as usize];
            self.sp = self.sp.wrapping_add(1);
            let high_byte: u8 = mem.wram[self.sp as usize];
            self.sp = self.sp.wrapping_add(1);
            self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
        }
    }

    fn reti(&mut self, mem: &mut Memory) {
        /* EI */
        self.ime_el_delay = true;
        /* RET */
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1);
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1);
        self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
    }

    /**
     *  This is a shorter and faster equivalent to CALL for suitable values of vec.
     *  Its possible values: (0x00, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, and 0x38).
     *  (- from: rgbds.gbdev.io)
     */
    fn rst_vec(&mut self, vec: u8, mem: &mut Memory) {
        let return_addr: u16 = self.pc;
        /* add to stack */
        self.sp = self.sp.wrapping_sub(1);
        mem.wram[self.sp as usize] = self.get_high(return_addr);
        self.sp = self.sp.wrapping_sub(1);
        mem.wram[self.sp as usize] = self.get_low(return_addr);

        self.pc = vec as u16;
    }

    /***************
     * ALU - 8 bit *
     ***************/

    fn adc_a_r8(&mut self, r8: u8) {
        let r: u8            = self.get_r8(r8);
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = r.overflowing_add(aux);

        self.set_flags_on_cond(FLAG_H, (r & 0x0F) + (self.acc & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn adc_a_hl(&mut self, mem: &mut Memory) {
        let hlm: u8          = mem.wram[self.get_hl() as usize];
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = hlm.overflowing_add(aux);
        
        self.set_flags_on_cond(FLAG_H, (hlm & 0x0F) + (self.acc & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn adc_a_n8(&mut self, n8: u8) {
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = n8.overflowing_add(aux);

        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) + (n8 & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn add_a_r8(&mut self, r8: u8) {
        let r: u8    = self.get_r8(r8);
        let sum: u16 = r as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(r, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        let sum:u16 = self.acc as u16 + hlm as u16;
        
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(hlm, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_n8(&mut self, n8: u8) {
        let sum:u16 = n8 as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(n8, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_sp_e8(&mut self, e8: i8) {
        let aux: i16 = self.sp.wrapping_add(e8 as u8 as u16) as i16;
        let sum: u16 = aux.cast_unsigned();

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(e8.cast_unsigned(), self.get_low(self.sp)));
        self.set_flags_on_cond(FLAG_C, self.overflow_bit7_u16(self.sp, e8 as u8 as u16));
        self.clear_flags(FLAG_N | FLAG_Z);
        self.sp = sum;
    }

    fn cp_a_r8(&mut self, r8: u8) {
        let r: u8      = self.get_r8(r8);
        let result: u8 = self.acc.wrapping_sub(r);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (r & 0x0F));
        self.set_flags_on_cond(FLAG_C, r > self.acc);
        self.set_flags(FLAG_N);
    }

    fn cp_a_hl(&mut self, mem: &mut Memory) {
        let hlm: u8    = mem.wram[self.get_hl() as usize];
        let result: u8 = self.acc.wrapping_sub(hlm);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (hlm & 0x0F));
        self.set_flags_on_cond(FLAG_C, hlm > self.acc);
        self.set_flags(FLAG_N);
    }

    fn cp_a_n8(&mut self, n8: u8) {
        let result: u8 = self.acc.wrapping_sub(n8);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (n8 & 0x0F));
        self.set_flags_on_cond(FLAG_C, n8 > self.acc);
        self.set_flags(FLAG_N);
    }

    fn sbc_a_r8(&mut self, r8: u8) {
        let aux: u8    = self.get_r8(r8).wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sbc_a_hl(&mut self, mem: &mut Memory) {
        let aux: u8    = mem.wram[self.get_hl() as usize].wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sbc_a_n8(&mut self, n8: u8) {
        let aux: u8    = n8.wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_r8(&mut self, r8: u8) {
        let r: u8      = self.get_r8(r8);
        let result: u8 = self.acc.wrapping_sub(r);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (r & 0x0F));
        self.set_flags_on_cond(FLAG_C, r > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_hl(&mut self, mem: &mut Memory) {
        let hlm: u8    = mem.wram[self.get_hl() as usize];
        let result: u8 = self.acc.wrapping_sub(hlm);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (hlm & 0x0F));
        self.set_flags_on_cond(FLAG_C, hlm > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_n8(&mut self, n8: u8) {
        let result: u8 = self.acc.wrapping_sub(n8);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (n8 & 0x0F));
        self.set_flags_on_cond(FLAG_C, n8 > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn and_a_r8(&mut self, r8: u8) {
        self.acc = self.acc & self.get_r8(r8);
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn and_a_n8(&mut self, n8: u8) {
        self.acc = self.acc & n8;
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn and_a_hl(&mut self, mem: &mut Memory) {
        self.acc &= mem.wram[self.get_hl() as usize];
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn dec_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, r.wrapping_sub(1u8));
        self.set_flags_on_cond(FLAG_H, r & 0x0F == 0);
        self.set_flags_on_cond(FLAG_Z, self.get_r8(r8) == 0);
        self.set_flags(FLAG_N);
    }

    fn dec_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = hlm.wrapping_sub(1u8);
        self.set_flags_on_cond(FLAG_H, hlm & 0x0F == 0);
        self.set_flags_on_cond(FLAG_Z, mem.wram[self.get_hl() as usize] == 0);
        self.set_flags(FLAG_N);
    }

    fn inc_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, r.wrapping_add(1u8));
        self.set_flags_on_cond(FLAG_H, r & 0x0F == 0x0F);
        self.set_flags_on_cond(FLAG_Z, self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N);
    }

    fn inc_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = hlm.wrapping_add(1u8);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(hlm, 1u8));
        self.set_flags_on_cond(FLAG_Z, mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N);
    }
    
    fn cpl(&mut self) {
        self.acc = !self.acc;
        self.set_flags(FLAG_N | FLAG_H);
    }

    fn or_a_r8(&mut self, r8: u8) {
        self.acc |= self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn or_a_hl(&mut self, mem: &mut Memory) {
        self.acc |= mem.wram[self.get_hl() as usize];
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn or_a_n8(&mut self, n8: u8) {
        self.acc |= n8;
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_r8(&mut self, r8: u8) {
        self.acc ^= self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_hl(&mut self, mem: &mut Memory) {
        self.acc ^= mem.wram[self.get_hl() as usize];
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_n8(&mut self, n8: u8) {
        self.acc ^= n8;
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn bit_u3_r8(&mut self, u3: u8, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, r & (1u8 << u3) == 0);
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_N);
    }

    fn bit_u3_hl(&mut self, u3: u8, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        self.set_flags_on_cond(FLAG_Z, hlm & (1u8 << u3) == 0);
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_N);
    }

    fn res_u3_r8(&mut self, bit: u8, r8: u8) {
        let value: u8 = self.get_r8(r8) & !(1u8 << bit);
        self.set_r8(r8, value);
    }

    fn res_u3_hl(&mut self, bit: u8, mem: &mut Memory) {
        let value: u8 = mem.wram[self.get_hl() as usize] & !(1u8 << bit);
        mem.wram[self.get_hl() as usize] = value;
    }

    fn set_u3_r8(&mut self, u3: u8, r8: u8) {
        self.set_r8(self.get_r8(r8) | (1u8 << u3));
    }

    fn set_u3_hl(&mut self, u3: u8, mem: &mut Memory) {
        mem.wram[self.get_hl() as usize] |= (1u8 << u3);
    }

    fn ccf(&mut self) {
        self.f ^= FLAG_C;
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn scf(&mut self) {
        self.f |= FLAG_C;
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rl_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, ((r & 0x7F) << 1) + self.get_flag(FLAG_C));
        self.set_flags_on_cond(FLAG_C , r & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rl_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = ((hlm & 0x7F) << 1) + self.get_flag(FLAG_C);
        self.set_flags_on_cond(FLAG_C , hlm & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rla(&mut self) {
        let fc: u8 = self.get_flag(FLAG_C);
        self.set_flags_on_cond(FLAG_C , self.acc & 0x80 != 0);
        self.acc = ((self.acc & 0x7F) << 1) + fc;
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rlc_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        let bit7: u8 = (r & 0x80) >> 7;
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.set_r8(r8, ((r & 0x7F) << 1) + (bit7 as u8));
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rlc_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        let bit7: u8 = (hlm & 0x80) >> 7;
        mem.wram[self.get_hl() as usize] = ((hlm & 0x7F) << 1) + (bit7 as u8);
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rlca(&mut self) {
        let bit7: u8 = (self.acc & 0x80) >> 7;
        self.acc = ((self.acc & 0x7F) << 1) + (bit7 as u8);
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rr_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, ((r & 0xFE) >> 1) + (self.get_flag(FLAG_C) << 7));
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rr_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = ((hlm & 0xFE) >> 1) + (self.get_flag(FLAG_C) << 7);
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rra(&mut self) {
        let fc: u8 = self.get_flag(FLAG_C);
        self.set_flags_on_cond(FLAG_C , self.acc & 0x01 != 0);
        self.acc = ((self.acc & 0xFE) >> 1) + (fc << 7);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rrc_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        let bit0: u8 = (r & 0x01) << 7;
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.set_r8(r8, ((r & 0xFE) >> 1) + (bit0 as u8));
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rrc_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        let bit0: u8 = (hlm & 0x01) << 7;
        mem.wram[self.get_hl() as usize] = ((hlm & 0xFE) >> 1) + (bit0 as u8);
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rrca(&mut self) {
        let bit0: u8 = (self.acc & 0x01) << 7;
        self.acc = ((self.acc & 0xFE) >> 1) + (bit0 as u8);
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn sla_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, (r & 0x7F) << 1);
        self.set_flags_on_cond(FLAG_C , r & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sla_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = (hlm & 0x7F) << 1;
        self.set_flags_on_cond(FLAG_C , hlm & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sra_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, ((r & 0xFE) >> 1) | (r & 0x80));
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sra_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = ((hlm & 0xFE) >> 1) | (hlm & 0x80);
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn srl_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_r8(r8, (r & 0xFE) >> 1);
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , self.get_r8(r8) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn srl_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        mem.wram[self.get_hl() as usize] = (hlm & 0xFE) >> 1;
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , mem.wram[self.get_hl() as usize] == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn swap_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.set_r8(r8, ((r & 0x0F) << 4) | ((r & 0xF0) >> 4));
        self.clear_flags(FLAG_N | FLAG_H | FLAG_C);
    }

    fn swap_hl(&mut self, mem: &mut Memory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        self.set_flags_on_cond(FLAG_Z, hlm == 0);
        mem.wram[self.get_hl() as usize] = ((hlm & 0x0F) << 4) | ((hlm & 0xF0) >> 4);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_C);
    }

    /****************
     * ALU - 16 bit *
     ****************/

    fn add_hl_r16(&mut self, r16: u8) {
        let hl: u16 = self.get_hl();
        let r: u16  = self.get_r16(r16);
        let sum: u32 = hl as u32 + r as u32;

        self.clear_flags(FLAG_N);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit11_u16(hl, r));
        self.set_flags_on_cond(FLAG_C, sum > 0xFFFF);
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn add_hl_sp(&mut self) {
        let hl: u16 = self.get_hl();
        let sum: u32 = self.sp as u32 + hl as u32;
        self.clear_flags(FLAG_N);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit11_u16(hl, self.sp));
        self.set_flags_on_cond(FLAG_C, sum > 0xFFFF);
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn dec_r16(&mut self, r16: u8) {
        self.set_r16(r16, self.get_r16(r16).wrapping_sub(1u16));
    }

    fn dec_sp(&mut self) {
        self.sp = self.sp.wrapping_sub(1u16);
    }

    fn inc_r16(&mut self, r16: u8) {
        self.set_r16(r16, self.get_r16(r16).wrapping_add(1u16));
    }

    fn inc_sp(&mut self) {
        self.sp = self.sp.wrapping_add(1u16);
    }


    /****************
     * Load - 8 bit *
     ****************/

    fn ld_r8_r8(&mut self, r_save: u8, r_copy: u8) {
        /*  Storing a register into itself is a no-op; however, some Game Boy emulators 
         *  interpret LD B,B as a breakpoint, or LD D,D as a debug message (such as BGB). 
         *  (from: rgbds.gbdev.io) */
        if r_save == r_copy {
            println!("Warning! : Load R8,R8 => Stored register into itself.");
        }
        self.set_r8(r_save, self.get_r8(r_copy));
    }

    fn ld_r8_n8(&mut self, r8: u8, n8: u8) {
        self.set_r8(r8, n8);
    }

    fn ld_hl_n8(&mut self, n8: u8, mem: &mut Memory) {
        mem.wram[self.get_hl() as usize] = n8;
    }

    fn ld_r8_hl(&mut self, r8: u8, mem: &mut Memory) {
        self.set_r8(r8, mem.wram[self.get_hl() as usize]);
    }

    fn ld_a_hld(&mut self, mem: &mut Memory) {
        let hl: u16 = self.get_hl();
        self.acc = mem.wram[hl as usize];
        self.set_hl(hl.wrapping_sub(1u16));
    }

    fn ld_a_hli(&mut self, mem: &mut Memory) {
        let hl: u16 = self.get_hl();
        self.acc = mem.wram[hl as usize];
        self.set_hl(hl.wrapping_add(1u16));
    }

    fn ld_hli_a(&mut self, mem: &mut Memory) {
        let hl: u16 = self.get_hl();
        mem.wram[hl as usize] = self.acc;
        self.set_hl(hl.wrapping_add(1u16));
    }

    fn ld_hld_a(&mut self, mem: &mut Memory) {
        let hl: u16 = self.get_hl();
        mem.wram[hl as usize] = self.acc;
        self.set_hl(hl.wrapping_sub(1u16));
    }


    /*****************
     * Load - 16 bit *
     *****************/

    fn ld_r16_n16(&mut self, r16: u8, n16: u16) {
        self.set_r16(r16, n16);
    }

    fn ld_r16_a(&mut self, r16: u8, mem: &mut Memory) {
        mem.wram[self.get_r16(r16) as usize] = self.acc;
    }

    fn ld_n16_a(&mut self, n16: u16, mem: &mut Memory) {
        mem.wram[n16 as usize] = self.acc;
    }

    fn ldh_n16_a(&mut self, n16: u16, mem: &mut Memory) {
        mem.wram[(0xFF00 | self.get_low(n16) as u16) as usize] = self.acc;
    }

    fn ldh_c_a(&mut self, mem: &mut Memory) {
        mem.wram[(0xFF00 | self.c as u16) as usize] = self.acc;
    }

    fn ld_a_r16(&mut self, r16: u8, mem: &mut Memory) {
        self.acc = mem.wram[self.get_r16(r16) as usize];
    }

    fn ld_a_n16(&mut self, n16: u16, mem: &mut Memory) {
        self.acc = mem.wram[n16 as usize];
    }

    fn ldh_a_n16(&mut self, n16: u16, mem: &mut Memory) {
        self.acc = mem.wram[(0xFF00 | (n16 & 0x00FF)) as usize];
    }

    fn ldh_a_c(&mut self, mem: &mut Memory) {
        self.acc = mem.wram[(0xFF00.wrapping_add(self.c as u16)) as usize];
    }

    fn ld_sp_n16(&mut self, n16: u16) {
        self.sp = n16;
    }

    fn ld_n16_sp(&mut self, n16: u16, mem: &mut Memory) {
        mem.wram[n16 as usize] = self.get_low(self.sp);
        mem.wram[(n16.wrapping_add(1u16)) as usize] = self.get_high(self.sp);
    }

    fn ld_hl_sp_e8(&mut self, e8:i8) {
        let offset:u8 = e8.cast_unsigned();
        let result = self.sp.wrapping_add(offset as u16);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(self.get_low(self.sp), offset));
        self.set_flags_on_cond(FLAG_C, self.overflow_bit7_u16(self.sp, offset as u16));
        self.clear_flags(FLAG_N | FLAG_Z);
        self.set_hl(result);
    }

    fn ld_sp_hl(&mut self) {
        self.sp = self.get_hl();
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers AF;
     */
    fn pop_af(&mut self, mem: &mut Memory) {
        /* Zero F */
        self.f &= FLAG_MASK;
        /* Set F */
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.set_flags(low_byte & 0xF0);
        self.sp = self.sp.wrapping_add(1u16);
        /* Set A */
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1u16);
        self.acc = high_byte;
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers paired as [hbyte, lbyte] 
     *  in one of the following ways: [B,C] [D, E] [L, H];
     */
    fn pop_r16(&mut self, r16: u8, mem: &mut Memory) {
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1u16);
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp = self.sp.wrapping_add(1u16);

        self.set_r16(r16, (high_byte as u16) << 8 | low_byte as u16);
    }

    fn push_af(&mut self, mem: &mut Memory) {
        self.sp = self.sp.wrapping_sub(1u16);
        mem.wram[self.sp as usize] = self.acc;
        self.sp = self.sp.wrapping_sub(1u16);
        mem.wram[self.sp as usize] = self.f;
    }

    fn push_r16(&mut self, r16: u8, mem: &mut Memory) {
        let value: u16 = self.get_r16(r16);
        self.sp = self.sp.wrapping_sub(1u16);
        mem.wram[self.sp as usize] = self.get_high(value);
        self.sp = self.sp.wrapping_sub(1u16);
        mem.wram[self.sp as usize] = self.get_low(value);
    }

    

}