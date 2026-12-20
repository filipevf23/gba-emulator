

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

const FLAG_Z:    u8 = 1 << 7;
const FLAG_N:    u8 = 1 << 6;
const FLAG_H:    u8 = 1 << 5;
const FLAG_C:    u8 = 1 << 4;
const FLAG_MASK: u8 = 0xF0;

pub struct CPU {
    i: u16,             // address bus
    acc: u8,            // accumulator  A
    f:u8,               // flag register: [Z, N, H, C, 0, 0, 0, 0]
    zero_flag: bool,     
    n_flag: bool,       // subtraction-flag
    half_carry: bool,   
    carry: bool,            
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
            zero_flag: false,
            n_flag: false,
            half_carry: false,
            carry: false, 
            pc: 0u16,
            sp: 0u16,
            v: [0u8; 6],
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

    // ===========================================
    //                   UTILS
    // ===========================================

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
    fn overflow_bit11_u16(a: u16, b: u16) {
        return (a & 0x0FFF) + (b & 0x0FFF) > 0x0FFF;
    }

    #[inline]
    fn set_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f |= flags;
    }

    #[inline]
    fn set_flags_on_cond(&mut self, flags:u8, cond: bool) {
        if cond {
            set_flags(flags);
        } else {
            clear_flags(flags);
        }
    }

    #[inline]
    fn clear_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f &= !flags;
    }

    #[inline]
    fn get_flag(&mut self, flag: u8) -> u8 {
        debug_assert!(flag & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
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
        return (self.b as u16) << 8 | self.c as u8;
    }

    #[inline]
    fn set_bc(&mut self, value: u16) {
        self.b = self.get_high(value);
        self.c = self.get_low(value);
    }

    #[inline]
    fn get_de(&mut self) -> u16 {
        return (self.d as u16) << 8 | self.e as u8;
    }

    #[inline]
    fn set_de(&mut self, value: u16) {
        self.d = self.get_high(value);
        self.e = self.get_low(value);
    }

    #[inline]
    fn get_hl(&mut self) -> u16 {
        return (self.h as u16) << 8 | self.l as u8;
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

    // ===========================================
    //          DIFFERENT TYPES OF OPCODES
    // ===========================================

    pub fn misc_control(&mut self, instruction: u8, mem: &mutMemory) {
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

    pub fn jump_calls(&mut self, instruction: u8, mem: &mutMemory) {

    }
    pub fn load_8bit(&mut self, instruction: u8, mem: &mutMemory) {

    }
    pub fn load_16bit(&mut self, instruction: u8, mem: &mutMemory) {

    }
    pub fn alu_8bit(&mut self, instruction: u8, mem: &mutMemory) {

    }
    pub fn alu_16bit(&mut self, instruction: u8, mem: &mutMemory) {

    }
    pub fn bit_inst(&mut self, instruction: u8, mem: &mutMemory) {

    }

    // ===========================================
    // SPECIFIC OPCODE FUNCTIONS
    // ===========================================

    /* Misc & Control */

    fn di(&mut self) {
        self.ime = false;
        self.ime_el_delay = false;
    }

    fn ei(&mut self) {
        self.ime_el_delay = true;
    }

    fn halt(&mut self) {
        println!("line 291, function halt: Must be implemented!");
    }

    /* Jump & Calls */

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
    
    /* Double Check */
    fn jr_n16(&mut self, n16: u16) {
        if (n16 % 0x100) == 0 {
            self.pc += (n16 % 0x100) as u16;
        } else {
            self.pc -= (n16 % 0x100) as u16;
        }
    }

    /* Double Check */
    fn jr_cc_n16(&mut self, cc: bool, n16: u16) {
        if cc {
            if (n16 % 0x100) == 0 {
                self.pc += (n16 % 0x100) as u16;
            } else {
                self.pc -= (n16 % 0x100) as u16;
            }
        }
    }

    /* ALU - 8 bit */

    fn adc_a_r8(&mut self, r8: u8) {
        let r: u8   = self.get_r8(r8);
        let aux: u8 = self.acc + self.get_flag(FLAG_H);
        let sum:u16 = r as u16 + aux as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(r, aux))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn adc_a_hl(&mut self, mem: &mutMemory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        let aux: u8 = self.acc + self.get_flag(FLAG_C);
        let sum:u16 = aux as u16 + hlm as u16;
        
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(hlm, aux))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn adc_a_n8(&mut self, n8: u8) {
        let aux: u8 = self.acc + self.get_flag(FLAG_H);
        let sum:u16 = n8 as u16 + aux as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(n8, aux))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_r8(&mut self, r8: u8) {
        let r: u8   = self.get_r8(r8);
        let sum:u16 = r as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(r, self.acc))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_hl(&mut self, mem: &mutMemory) {
        let hlm: u8 = mem.wram[self.get_hl() as usize];
        let sum:u16 = self.acc as u16 + hlm as u16;
        
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(hlm, self.acc))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_n8(&mut self, n8: u8) {
        let sum:u16 = n8 as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(n8, self.acc))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_sp_e8(&mut self, e8: i8) {
        let aux: i16 = i16::from(self.sp) + e8 as i16;
        let sum: u16 = aux.cast_unsigned();

        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(e8.cast_unsigned(), self.acc))
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N | FLAG_Z);
        self.sp = (sum & 0xFF) as u8;
    }

    fn and_a_r8(&mut self, r8: u8) {
        self.acc = self.acc & self.get_r8(r8);
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_Z | FLAG_N | FLAG_C);
    }

    fn and_a_n8(&mut self, n8: u8) {
        self.acc = self.acc & n8;
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_Z | FLAG_N | FLAG_C);
    }

    fn dec_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        set_r8(--r);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(r, 1u8));
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.set_flags(FLAG_N);
    }

    fn dec_hl(&mut self, mem: &mutMemory) {
        let hl: u8 = mem.wram[self.get_hl() as usize];
        self.set_hl(--hl)
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(hl, 1u8));
        self.set_flags_on_cond(FLAG_Z, hl == 0);
        self.set_flags(FLAG_N);
    }

    fn inc_r8(&mut self, r: u8) {
        let r: u8 = self.get_r8(r8);
        set_r8(r+1);
        self.set_flags_on_cond(FLAG_H, self.overflow_bit3_u8(r, 1u8));
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.clear_flags(FLAG_N);
    }

    /* ALU - 16 bit */

    fn add_hl_r16(&mut self, r16: u8) {
        let hl: u16 = self.get_hl();
        let r: u16  = self.get_r16(r16);

        let sum: u32 = hl as u32 + r as u32;
        self.clear_flags(FLAG_N);
        
        if ((hl & 0x0FFF) + (r & 0x0FFF)) > 0x0FFF {
            self.set_flags(FLAG_H);
        } else {
            self.clear_flags(FLAG_H);
        }
        self.set_flags_on_cond(FLAG_H, self.overflow_bit11_u16(hl, r));

        self.set_flags_on_cond(FLAG_C, sum > 0xFFFF);
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn add_hl_sp(&mut self) {
        let hl: u16 = self.get_hl();
        let sum: u32 = self.sp as u32 + hl as u32;
        self.n_flag = false;
        if (this.sp & 0x0FFF) + (hl & 0x0FFF) > 0x0FFF {
            self.set_flags(FLAG_H);
        }
        if sum > 0xFFFF {
            self.set_flags(FLAG_C);
        }
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn and_a_hl(&mut self, mem: &mutMemory) {
        self.acc = self.acc & mem.wram[(self.v[H] << 8 + self.v[L]) as usize];
        self.zero_flag = false;
        self.n_flag = false;
        self.half_carry = true;
        self.carry = false;
    }
    // There are missing instructions between these two

    fn dec_r16(&mut self, r: usize) {
        self.v[r] -= 1u16;
    }

    fn dec_sp(&mut self) {
        self.sp -= 1u16;
    }

    fn inc_hl(&mut self, mem: &mutMemory) {
        self.half_carry = (mem.wram[(self.v[H] << 8 + self.v[L]) as usize] % 0x10) == 0xF;
        mem.wram[(self.v[H] << 8 + self.v[L]) as usize] += 1u8;
        self.zero_flag = mem.wram[(self.v[H] << 8 + self.v[L]) as usize] == 0u8;
        self.n_flag = false;
    }

    fn inc_r16(&mut self, r:usize) {
        if self.v[r+1] == 0xFFu8 {
            self.v[r+1] = 0u8;
            if self.v[r] == 0xFFu8 {
                self.v[r] = 0u8;
            } else {
                self.v[r] += 1;
            }
        } else {
            self.v[r+1] += 1;
        }
    }

    fn inc_sp(&mut self) {
        if self.sp == 0xFFFF {
            self.sp = 0u16;
        } else {
            self.sp += 1u16;
        }
    }

    /* Load - 8 bit */

    fn ld_r8_r8(&mut self, r_save: usize, r_copy: usize) {
        if r_save == r_copy {
            println!("Warning! : Load R8,R8 => Stored register into itself.");
        }
        self.v[r_save] = self.v[r_copy];
    }

    fn ld_r8_n8(&mut self, r: usize, n8: u8) {
        self.v[r] = n8;
    }

    fn ld_hl_n8(&mut self, n8: u8, mem: &mutMemory) {
        mem.wram[((self.v[H] << 8) + self.v[L]) as usize] = n8;
    }

    fn ld_r8_hl(&mut self, r: usize, mem: &mutMemory) {
        self.v[r] = mem.wram[((self.v[H] << 8) + self.v[L]) as usize];
    }

    fn ld_a_hld(&mut self, mem: &mutMemory) {
        self.acc = mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize];
        if self.v[L] == 0u8 {
            if self.v[H] == 0u8 {
                self.v[H] = 0xFF;
            } else {
                self.v[H] -= 1u8;
            }
            self.v[L] = 0xFF;
        } else {
            self.v[L] -= 1u8;
        }
    }

    fn ld_a_hli(&mut self, mem: &mutMemory) {
        self.acc = mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize];
        if self.v[L] == 0xFF {
            if self.v[H] == 0xFF {
                self.v[H] = 0u8;
            } else {
                self.v[H] += 1u8;
            }
            self.v[L] = 0u8;
        } else {
            self.v[L] += 1u8;
        }
    }

    /* Load - 16 bit */

    fn ld_r16_n16(&mut self, r: usize, n16: u16) {
        self.v[r] = (n16 / 0x100) as u8;
        self.v[r+1] = (n16 % 0x100) as u8;
    }

    fn ld_r16_a(&mut self, r: usize, mem: &mutMemory) {
        mem.wram[((self.v[r] << 8) + self.v[r+1]) as usize] = self.acc;
    }

    fn ld_n16_a(&mut self, n16: u16, mem: &mutMemory) {
        mem.wram[n16 as usize] = self.acc;
    }

    fn ldh_n16_a(&mut self, n16: u16, mem: &mutMemory) {
        mem.wram[(0xFF00 + (n16 % 0x100)) as usize] = self.acc;
    }

    fn ldh_c_a(&mut self, mem: &mutMemory) {
        mem.wram[(0xFF00 + self.v[C]) as usize] = self.acc;
    }

    fn ld_a_r16(&mut self, r: usize, mem: &mutMemory) {
        self.acc = mem.wram[((self.v[r] << 8)as u16 + self.v[r+1]) as usize];
    }

    fn ld_a_n16(&mut self, n16: u16, mem: &mutMemory) {
        self.acc = mem.wram[n16 as usize];
    }

    fn ldh_a_n16(&mut self, n16: u16, mem: &mutMemory) {
        self.acc = mem.wram[(0xFF00 + (n16 % 0x100)) as usize];
    }

    fn ldh_a_c(&mut self, mem: &mutMemory) {
        self.acc = mem.wram[(0xFF00 + self.v[C]) as usize];
    }

    fn ld_hli_a(&mut self, mem: &mutMemory) {
        mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize] = self.acc;
        if self.v[L] == 0xFF {
            if self.v[H] == 0xFF {
                self.v[H] = 0u8;
            } else {
                self.v[H] += 1u8;
            }
            self.v[L] = 0u8;
        } else {
            self.v[L] += 1u8;
        }
    }

    fn ld_hld_a(&mut self, mem: &mutMemory) {
        mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize] = self.acc;
        if self.v[L] == 0u8 {
            if self.v[H] == 0u8 {
                self.v[H] = 0xFF;
            } else {
                self.v[H] -= 1u8;
            }
            self.v[L] = 0xFF;
        } else {
            self.v[L] -= 1u8;
        }
    }

    fn ld_sp_n16(&mut self, n16: u16) {
        self.sp = n16;
    }

    fn ld_n16_sp(&mut self, n16: u16, mem: &mutMemory) {
        let little:u8 = self.sp & 0xFF;
        let big:u8 = (self.sp >> 8) & 0xFF;
        mem.wram[n16 as usize] = little;
        mem.wram[(n16 + 1u16) as usize] = big;
    }

    fn ld_hl_sp_e8(&mut self, e8:u8, mem: &mutMemory) {
        let offset:i8 = e8 as i8;
        let result:u16 = self.sp.wrapping_add_signed(offset as i16);
        self.half_carry = (self.sp & 0x0F) + (e8 & 0x0F) > 0x0F
        self.carry = (self.sp & 0x00FF) + e8 > 0x00FF; 
    }

    fn ld_sp_hl(&mut self) {
        self.sp = ((self.v[H] as u16) << 8) | (self.v[L] as u16);
    }

    fn nop(&mut self) {
    }

    fn or_a_r8(&mut self, r8: u8) {
        self.acc = r8 | acc;
        self.zero_flag = self.acc == 0u8;
    }

    fn or_a_hl(&mut self, mem: &mut Memory) {
        let addr: u16 = ((self.v[H] as u16) << 8) | (self.v[L] as u16);
        self.acc |= mem.wram[addr as usize];
        self.zero_flag = self.acc == 0u8;
    }

    fn or_a_n8(&mut self, n8: u8) {
        self.acc |= n8;
        self.zero_flag = self.acc == 0u8;
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers AF;
     */
    fn pop_af(&mut self, mem: &mut Memory) {
        /* Set F */
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.set_flags(low_byte & 0xF0);
        self.sp++;
        /* Set A */
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp++;
        self.acc = high_byte;
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers paired as [hbyte, lbyte] 
     *  in one of the following ways: [B,C] [D, E] [L, H];
     */
    fn pop_r16(&mut self, r16: u16, mem: &mut Memory) {
        let low_byte: u8 = mem.wram[self.sp as usize];
        self.sp++;
        let high_byte: u8 = mem.wram[self.sp as usize];
        self.sp++;

        self.set_r16(r16, high_byte, low_byte)
    }

    fn push_af(&mut self) {

    }

    fn push_r16(&mut self, r16: u16) {
        
    }

    fn res_u3_r8(&mut self, r8: u8) {

    }

    fn res_u3_hl(&mut self) {
        
    }

}