use super::{Cpu, StatusFlags};
use crate::bus::SystemBus;

#[derive(Debug, Clone, Copy)]
enum ShiftKind {
    Lsl,
    Lsr,
    Asr,
}

#[derive(Debug, Clone, Copy)]
enum AddSubKind {
    Add,
    Sub,
}

#[derive(Debug, Clone, Copy)]
enum ImmediateKind {
    Mov,
    Cmp,
    Add,
    Sub,
}

#[derive(Debug, Clone, Copy)]
enum AluOp {
    And,
    Eor,
    Lsl,
    Lsr,
    Asr,
    Adc,
    Sbc,
    Ror,
    Tst,
    Neg,
    Cmp,
    Cmn,
    Orr,
    Mul,
    Bic,
    Mvn,
}

#[derive(Debug, Clone, Copy)]
enum HiRegisterOp {
    Add,
    Cmp,
    Mov,
}

#[derive(Debug, Clone, Copy)]
enum LoadStoreKind {
    StoreWord,
    StoreByte,
    LoadWord,
    LoadByte,
}

#[derive(Debug, Clone, Copy)]
enum Condition {
    Eq,
    Ne,
    Cs,
    Cc,
    Mi,
    Pl,
    Vs,
    Vc,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
}

#[derive(Debug, Clone, Copy)]
enum BranchKind {
    Unconditional(i32),
    Conditional(Condition, i32),
}

#[derive(Debug, Clone, Copy)]
enum ThumbInstruction {
    MoveShifted {
        kind: ShiftKind,
        offset: u8,
        rm: u8,
        rd: u8,
    },
    AddSub {
        kind: AddSubKind,
        rn: u8,
        rm: u8,
        rd: u8,
        immediate: bool,
        imm3: u8,
    },
    Immediate {
        kind: ImmediateKind,
        rd: u8,
        imm: u8,
    },
    Alu {
        op: AluOp,
        rm: u8,
        rd: u8,
    },
    HiRegister {
        op: HiRegisterOp,
        rm: u8,
        rd: u8,
    },
    Bx {
        rm: u8,
    },
    Branch(BranchKind),
    LoadLiteral {
        rd: u8,
        imm: u8,
    },
    LoadStoreRegister {
        kind: LoadStoreKind,
        rb: u8,
        rm: u8,
        rd: u8,
    },
    LoadStoreImmediate {
        kind: LoadStoreKind,
        rb: u8,
        rd: u8,
        offset: u8,
    },
    AddPcSp {
        use_sp: bool,
        rd: u8,
        imm: u8,
    },
    Undefined(u16),
}

pub(super) fn execute(cpu: &mut Cpu, bus: &mut SystemBus, opcode: u16) -> u32 {
    match decode(opcode) {
        ThumbInstruction::MoveShifted {
            kind,
            offset,
            rm,
            rd,
        } => {
            let value = cpu.registers().get(rm as usize);
            let carry_in = cpu.registers().cpsr().carry();
            let (result, carry) = match kind {
                ShiftKind::Lsl => lsl(value, offset, carry_in),
                ShiftKind::Lsr => lsr(value, offset, carry_in),
                ShiftKind::Asr => asr(value, offset, carry_in),
            };
            cpu.registers_mut().set(rd as usize, result);
            let cpsr = cpu.registers_mut().cpsr_mut();
            cpsr.set_nz(result);
            if offset != 0 {
                cpsr.set_carry(carry);
            }
            1
        }
        ThumbInstruction::AddSub {
            kind,
            rn,
            rm,
            rd,
            immediate,
            imm3,
        } => {
            let lhs = cpu.registers().get(rn as usize);
            let rhs = if immediate {
                imm3 as u32
            } else {
                cpu.registers().get(rm as usize)
            };
            let (result, carry, overflow) = match kind {
                AddSubKind::Add => add_with_carry(lhs, rhs, false),
                AddSubKind::Sub => add_with_carry(lhs, !rhs, true),
            };
            cpu.registers_mut().set(rd as usize, result);
            let cpsr = cpu.registers_mut().cpsr_mut();
            cpsr.set_nz(result);
            cpsr.set_carry(carry);
            cpsr.set_overflow(overflow);
            1
        }
        ThumbInstruction::Immediate { kind, rd, imm } => {
            match kind {
                ImmediateKind::Mov => {
                    cpu.registers_mut().set(rd as usize, imm as u32);
                    cpu.registers_mut().cpsr_mut().set_nz(imm as u32);
                }
                ImmediateKind::Cmp => {
                    let lhs = cpu.registers().get(rd as usize);
                    let (result, carry, overflow) = add_with_carry(lhs, !(imm as u32), true);
                    let cpsr = cpu.registers_mut().cpsr_mut();
                    cpsr.set_nz(result);
                    cpsr.set_carry(carry);
                    cpsr.set_overflow(overflow);
                }
                ImmediateKind::Add => {
                    let lhs = cpu.registers().get(rd as usize);
                    let (result, carry, overflow) = add_with_carry(lhs, imm as u32, false);
                    cpu.registers_mut().set(rd as usize, result);
                    let cpsr = cpu.registers_mut().cpsr_mut();
                    cpsr.set_nz(result);
                    cpsr.set_carry(carry);
                    cpsr.set_overflow(overflow);
                }
                ImmediateKind::Sub => {
                    let lhs = cpu.registers().get(rd as usize);
                    let (result, carry, overflow) = add_with_carry(lhs, !(imm as u32), true);
                    cpu.registers_mut().set(rd as usize, result);
                    let cpsr = cpu.registers_mut().cpsr_mut();
                    cpsr.set_nz(result);
                    cpsr.set_carry(carry);
                    cpsr.set_overflow(overflow);
                }
            }
            1
        }
        ThumbInstruction::Alu { op, rm, rd } => {
            let destination = cpu.registers().get(rd as usize);
            let operand = cpu.registers().get(rm as usize);
            let carry_in = cpu.registers().cpsr().carry();
            let (result, carry_out, overflow, write_back) = match op {
                AluOp::And => (destination & operand, carry_in, false, true),
                AluOp::Eor => (destination ^ operand, carry_in, false, true),
                AluOp::Lsl => {
                    let (shifted, carry_flag) = lsl(destination, (operand & 0xFF) as u8, carry_in);
                    (shifted, carry_flag, false, true)
                }
                AluOp::Lsr => {
                    let (shifted, carry_flag) = lsr(destination, (operand & 0xFF) as u8, carry_in);
                    (shifted, carry_flag, false, true)
                }
                AluOp::Asr => {
                    let (shifted, carry_flag) = asr(destination, (operand & 0xFF) as u8, carry_in);
                    (shifted, carry_flag, false, true)
                }
                AluOp::Adc => {
                    let (sum, carry_flag, overflow_flag) =
                        add_with_carry(destination, operand, carry_in);
                    (sum, carry_flag, overflow_flag, true)
                }
                AluOp::Sbc => {
                    let (difference, carry_flag, overflow_flag) =
                        add_with_carry(destination, !operand, carry_in);
                    (difference, carry_flag, overflow_flag, true)
                }
                AluOp::Ror => {
                    let (rotated, carry_flag, overflow_flag) =
                        ror(destination, (operand & 0xFF) as u8, carry_in);
                    (rotated, carry_flag, overflow_flag, true)
                }
                AluOp::Tst => (destination & operand, carry_in, false, false),
                AluOp::Neg => {
                    let (negated, carry_flag, overflow_flag) = add_with_carry(0, !operand, true);
                    (negated, carry_flag, overflow_flag, true)
                }
                AluOp::Cmp => {
                    let (difference, carry_flag, overflow_flag) =
                        add_with_carry(destination, !operand, true);
                    (difference, carry_flag, overflow_flag, false)
                }
                AluOp::Cmn => {
                    let (sum, carry_flag, overflow_flag) =
                        add_with_carry(destination, operand, false);
                    (sum, carry_flag, overflow_flag, false)
                }
                AluOp::Orr => (destination | operand, carry_in, false, true),
                AluOp::Mul => (destination.wrapping_mul(operand), carry_in, false, true),
                AluOp::Bic => (destination & !operand, carry_in, false, true),
                AluOp::Mvn => (!operand, carry_in, false, true),
            };

            let cpsr = cpu.registers_mut().cpsr_mut();
            cpsr.set_nz(result);
            cpsr.set_carry(carry_out);
            cpsr.set_overflow(overflow);

            if write_back {
                cpu.registers_mut().set(rd as usize, result);
            }

            if matches!(op, AluOp::Mul) { 3 } else { 1 }
        }
        ThumbInstruction::HiRegister { op, rm, rd } => {
            let destination = cpu.registers().get(rd as usize);
            let operand = cpu.registers().get(rm as usize);
            match op {
                HiRegisterOp::Add => {
                    let (sum, carry_out, overflow) = add_with_carry(destination, operand, false);
                    cpu.registers_mut().set(rd as usize, sum);
                    let cpsr = cpu.registers_mut().cpsr_mut();
                    cpsr.set_nz(sum);
                    cpsr.set_carry(carry_out);
                    cpsr.set_overflow(overflow);
                }
                HiRegisterOp::Cmp => {
                    let (difference, carry_out, overflow) =
                        add_with_carry(destination, !operand, true);
                    let cpsr = cpu.registers_mut().cpsr_mut();
                    cpsr.set_nz(difference);
                    cpsr.set_carry(carry_out);
                    cpsr.set_overflow(overflow);
                }
                HiRegisterOp::Mov => {
                    cpu.registers_mut().set(rd as usize, operand);
                    cpu.registers_mut().cpsr_mut().set_nz(operand);
                }
            }
            1
        }
        ThumbInstruction::Bx { rm } => {
            let target = cpu.registers().get(rm as usize);
            let thumb = target & 1 == 1;
            cpu.registers_mut().cpsr_mut().set_thumb(thumb);
            cpu.registers_mut().set_pc(target & !1);
            3
        }
        ThumbInstruction::Branch(kind) => {
            match kind {
                BranchKind::Unconditional(offset) => {
                    let target = add_signed(cpu.registers().pc(), offset);
                    cpu.registers_mut().set_pc(target & !1);
                }
                BranchKind::Conditional(cond, offset) => {
                    if condition_passed(cond, cpu) {
                        let target = add_signed(cpu.registers().pc(), offset);
                        cpu.registers_mut().set_pc(target & !1);
                    }
                }
            }
            3
        }
        ThumbInstruction::LoadLiteral { rd, imm } => {
            let base = cpu.registers().visible_pc() & !3;
            let addr = base.wrapping_add(u32::from(imm) << 2);
            let value = bus.read_u32(addr);
            cpu.registers_mut().set(rd as usize, value);
            2
        }
        ThumbInstruction::LoadStoreRegister { kind, rb, rm, rd } => {
            let base = cpu.registers().get(rb as usize);
            let offset = cpu.registers().get(rm as usize);
            memory_access(kind, base.wrapping_add(offset), rd, cpu, bus);
            2
        }
        ThumbInstruction::LoadStoreImmediate {
            kind,
            rb,
            rd,
            offset,
        } => {
            let base = cpu.registers().get(rb as usize);
            let addr = match kind {
                LoadStoreKind::StoreWord | LoadStoreKind::LoadWord => {
                    base.wrapping_add(u32::from(offset) << 2)
                }
                _ => base.wrapping_add(u32::from(offset)),
            };
            memory_access(kind, addr, rd, cpu, bus);
            2
        }
        ThumbInstruction::AddPcSp { use_sp, rd, imm } => {
            let base = if use_sp {
                cpu.registers().sp()
            } else {
                cpu.registers().visible_pc() & !3
            };
            let value = base.wrapping_add(u32::from(imm) << 2);
            cpu.registers_mut().set(rd as usize, value);
            1
        }
        ThumbInstruction::Undefined(op) => {
            tracing::warn!(opcode = op, "unimplemented THUMB instruction");
            1
        }
    }
}

fn decode(opcode: u16) -> ThumbInstruction {
    if opcode & 0xE000 == 0x0000 {
        if opcode & 0x1800 != 0x1800 {
            let kind = match (opcode >> 11) & 0x3 {
                0b00 => ShiftKind::Lsl,
                0b01 => ShiftKind::Lsr,
                _ => ShiftKind::Asr,
            };
            ThumbInstruction::MoveShifted {
                kind,
                offset: ((opcode >> 6) & 0x1F) as u8,
                rm: ((opcode >> 3) & 0x7) as u8,
                rd: (opcode & 0x7) as u8,
            }
        } else {
            ThumbInstruction::AddSub {
                kind: if (opcode >> 9) & 0x1 == 1 {
                    AddSubKind::Sub
                } else {
                    AddSubKind::Add
                },
                rn: ((opcode >> 3) & 0x7) as u8,
                rm: ((opcode >> 6) & 0x7) as u8,
                rd: (opcode & 0x7) as u8,
                immediate: (opcode >> 10) & 0x1 == 1,
                imm3: ((opcode >> 6) & 0x7) as u8,
            }
        }
    } else if opcode & 0xE000 == 0x2000 {
        let kind = match (opcode >> 11) & 0x3 {
            0b00 => ImmediateKind::Mov,
            0b01 => ImmediateKind::Cmp,
            0b10 => ImmediateKind::Add,
            _ => ImmediateKind::Sub,
        };
        ThumbInstruction::Immediate {
            kind,
            rd: ((opcode >> 8) & 0x7) as u8,
            imm: (opcode & 0xFF) as u8,
        }
    } else if opcode & 0xFC00 == 0x4000 {
        let op = match (opcode >> 6) & 0xF {
            0x0 => AluOp::And,
            0x1 => AluOp::Eor,
            0x2 => AluOp::Lsl,
            0x3 => AluOp::Lsr,
            0x4 => AluOp::Asr,
            0x5 => AluOp::Adc,
            0x6 => AluOp::Sbc,
            0x7 => AluOp::Ror,
            0x8 => AluOp::Tst,
            0x9 => AluOp::Neg,
            0xA => AluOp::Cmp,
            0xB => AluOp::Cmn,
            0xC => AluOp::Orr,
            0xD => AluOp::Mul,
            0xE => AluOp::Bic,
            _ => AluOp::Mvn,
        };
        ThumbInstruction::Alu {
            op,
            rm: ((opcode >> 3) & 0x7) as u8,
            rd: (opcode & 0x7) as u8,
        }
    } else if opcode & 0xFC00 == 0x4400 {
        let op_bits = (opcode >> 8) & 0x3;
        let rm = ((((opcode >> 6) & 0x1) << 3) | ((opcode >> 3) & 0x7)) as u8;
        let rd = ((((opcode >> 7) & 0x1) << 3) | (opcode & 0x7)) as u8;
        match op_bits {
            0b00 => ThumbInstruction::HiRegister {
                op: HiRegisterOp::Add,
                rm,
                rd,
            },
            0b01 => ThumbInstruction::HiRegister {
                op: HiRegisterOp::Cmp,
                rm,
                rd,
            },
            0b10 => ThumbInstruction::HiRegister {
                op: HiRegisterOp::Mov,
                rm,
                rd,
            },
            _ => ThumbInstruction::Bx { rm },
        }
    } else if opcode & 0xF800 == 0x4800 {
        ThumbInstruction::LoadLiteral {
            rd: ((opcode >> 8) & 0x7) as u8,
            imm: (opcode & 0xFF) as u8,
        }
    } else if opcode & 0xF800 == 0x5000 {
        let kind = match (opcode >> 9) & 0x3 {
            0b00 => LoadStoreKind::StoreWord,
            0b01 => LoadStoreKind::StoreByte,
            0b10 => LoadStoreKind::LoadWord,
            _ => LoadStoreKind::LoadByte,
        };
        ThumbInstruction::LoadStoreRegister {
            kind,
            rm: ((opcode >> 6) & 0x7) as u8,
            rb: ((opcode >> 3) & 0x7) as u8,
            rd: (opcode & 0x7) as u8,
        }
    } else if opcode & 0xF000 == 0x6000 {
        let kind = match (opcode >> 11) & 0x3 {
            0b00 => LoadStoreKind::StoreWord,
            0b01 => LoadStoreKind::LoadWord,
            0b10 => LoadStoreKind::StoreByte,
            _ => LoadStoreKind::LoadByte,
        };
        ThumbInstruction::LoadStoreImmediate {
            kind,
            rb: ((opcode >> 3) & 0x7) as u8,
            rd: (opcode & 0x7) as u8,
            offset: ((opcode >> 6) & 0x1F) as u8,
        }
    } else if opcode & 0xF000 == 0xA000 {
        ThumbInstruction::AddPcSp {
            use_sp: (opcode & 0x0800) != 0,
            rd: ((opcode >> 8) & 0x7) as u8,
            imm: (opcode & 0xFF) as u8,
        }
    } else if opcode & 0xF000 == 0xD000 {
        let cond = match (opcode >> 8) & 0xF {
            0x0 => Condition::Eq,
            0x1 => Condition::Ne,
            0x2 => Condition::Cs,
            0x3 => Condition::Cc,
            0x4 => Condition::Mi,
            0x5 => Condition::Pl,
            0x6 => Condition::Vs,
            0x7 => Condition::Vc,
            0x8 => Condition::Hi,
            0x9 => Condition::Ls,
            0xA => Condition::Ge,
            0xB => Condition::Lt,
            0xC => Condition::Gt,
            0xD => Condition::Le,
            _ => return ThumbInstruction::Undefined(opcode),
        };
        let offset = sign_extend_branch8((opcode & 0xFF) as u8);
        ThumbInstruction::Branch(BranchKind::Conditional(cond, offset))
    } else if opcode & 0xF800 == 0xE000 {
        let offset = sign_extend_branch11(opcode & 0x7FF);
        ThumbInstruction::Branch(BranchKind::Unconditional(offset))
    } else {
        ThumbInstruction::Undefined(opcode)
    }
}

fn memory_access(kind: LoadStoreKind, addr: u32, rd: u8, cpu: &mut Cpu, bus: &mut SystemBus) {
    match kind {
        LoadStoreKind::StoreWord => {
            let value = cpu.registers().get(rd as usize);
            bus.write_u32(addr & !3, value);
        }
        LoadStoreKind::StoreByte => {
            let value = cpu.registers().get(rd as usize) as u8;
            bus.write_u8(addr, value);
        }
        LoadStoreKind::LoadWord => {
            let value = bus.read_u32(addr & !3);
            cpu.registers_mut().set(rd as usize, value);
        }
        LoadStoreKind::LoadByte => {
            let value = bus.read_u8(addr);
            cpu.registers_mut().set(rd as usize, value as u32);
        }
    }
}

fn condition_passed(cond: Condition, cpu: &Cpu) -> bool {
    let flags = cpu.registers().cpsr().flags();
    match cond {
        Condition::Eq => flags.contains(StatusFlags::ZERO),
        Condition::Ne => !flags.contains(StatusFlags::ZERO),
        Condition::Cs => flags.contains(StatusFlags::CARRY),
        Condition::Cc => !flags.contains(StatusFlags::CARRY),
        Condition::Mi => flags.contains(StatusFlags::NEGATIVE),
        Condition::Pl => !flags.contains(StatusFlags::NEGATIVE),
        Condition::Vs => flags.contains(StatusFlags::OVERFLOW),
        Condition::Vc => !flags.contains(StatusFlags::OVERFLOW),
        Condition::Hi => flags.contains(StatusFlags::CARRY) && !flags.contains(StatusFlags::ZERO),
        Condition::Ls => !flags.contains(StatusFlags::CARRY) || flags.contains(StatusFlags::ZERO),
        Condition::Ge => {
            flags.contains(StatusFlags::NEGATIVE) == flags.contains(StatusFlags::OVERFLOW)
        }
        Condition::Lt => {
            flags.contains(StatusFlags::NEGATIVE) != flags.contains(StatusFlags::OVERFLOW)
        }
        Condition::Gt => {
            !flags.contains(StatusFlags::ZERO)
                && (flags.contains(StatusFlags::NEGATIVE) == flags.contains(StatusFlags::OVERFLOW))
        }
        Condition::Le => {
            flags.contains(StatusFlags::ZERO)
                || (flags.contains(StatusFlags::NEGATIVE) != flags.contains(StatusFlags::OVERFLOW))
        }
    }
}

fn add_with_carry(lhs: u32, rhs: u32, carry_in: bool) -> (u32, bool, bool) {
    let (partial, carry_a) = lhs.overflowing_add(rhs);
    let (result, carry_b) = partial.overflowing_add(u32::from(carry_in));
    let carry_out = carry_a || carry_b;
    let lhs_sign = (lhs >> 31) & 1;
    let rhs_sign = (rhs >> 31) & 1;
    let result_sign = (result >> 31) & 1;
    let overflow = (lhs_sign == rhs_sign) && (lhs_sign != result_sign);
    (result, carry_out, overflow)
}

fn lsl(value: u32, amount: u8, carry_in: bool) -> (u32, bool) {
    match amount {
        0 => (value, carry_in),
        1..=31 => (value << amount, (value >> (32 - amount)) & 1 == 1),
        32 => (0, value & 1 == 1),
        _ => (0, false),
    }
}

fn lsr(value: u32, amount: u8, carry_in: bool) -> (u32, bool) {
    match amount {
        0 => (value, carry_in),
        1..=31 => (value >> amount, (value >> (amount - 1)) & 1 == 1),
        32 => (0, (value >> 31) & 1 == 1),
        _ => (0, false),
    }
}

fn asr(value: u32, amount: u8, carry_in: bool) -> (u32, bool) {
    match amount {
        0 => (value, carry_in),
        1..=31 => {
            let signed = i32::from_ne_bytes(value.to_ne_bytes());
            let shifted = signed >> amount;
            let carry = ((signed >> (amount - 1)) & 1) != 0;
            (u32::from_ne_bytes(shifted.to_ne_bytes()), carry)
        }
        _ => {
            let signed = i32::from_ne_bytes(value.to_ne_bytes());
            let carry = signed < 0;
            let filled: i32 = if carry { -1 } else { 0 };
            (u32::from_ne_bytes(filled.to_ne_bytes()), carry)
        }
    }
}

fn ror(value: u32, amount: u8, carry_in: bool) -> (u32, bool, bool) {
    let amount = amount % 32;
    if amount == 0 {
        (value, carry_in, false)
    } else {
        let result = value.rotate_right(u32::from(amount));
        (result, (result >> 31) & 1 == 1, false)
    }
}

fn sign_extend_branch8(value: u8) -> i32 {
    i32::from(i8::from_ne_bytes([value])) << 1
}

fn sign_extend_branch11(value: u16) -> i32 {
    let raw = i32::from(value & 0x7FF);
    let extended = if (value & 0x400) != 0 {
        raw | !0x7FF
    } else {
        raw
    };
    extended << 1
}

fn add_signed(base: u32, offset: i32) -> u32 {
    let magnitude = offset.unsigned_abs();
    if offset.is_negative() {
        base.wrapping_sub(magnitude)
    } else {
        base.wrapping_add(magnitude)
    }
}
