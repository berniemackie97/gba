use super::{Cpu, CpuError, StatusFlags};
use crate::bus::SystemBus;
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
    Al,
}

impl Condition {
    fn from_u32(value: u32) -> Option<Self> {
        match value {
            0x0 => Some(Self::Eq),
            0x1 => Some(Self::Ne),
            0x2 => Some(Self::Cs),
            0x3 => Some(Self::Cc),
            0x4 => Some(Self::Mi),
            0x5 => Some(Self::Pl),
            0x6 => Some(Self::Vs),
            0x7 => Some(Self::Vc),
            0x8 => Some(Self::Hi),
            0x9 => Some(Self::Ls),
            0xA => Some(Self::Ge),
            0xB => Some(Self::Lt),
            0xC => Some(Self::Gt),
            0xD => Some(Self::Le),
            0xE => Some(Self::Al),
            _ => None,
        }
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn execute(
    cpu: &mut Cpu,
    _bus: &mut SystemBus,
    opcode: u32,
    fetch_pc: u32,
) -> Result<u32, CpuError> {
    let condition_field = (opcode >> 28) & 0xF;
    let condition =
        Condition::from_u32(condition_field).ok_or(CpuError::ArmNotImplemented(opcode))?;
    if !condition_passed(condition, cpu) {
        return Ok(1);
    }

    let group = (opcode >> 25) & 0b111;
    match group {
        0b001 => execute_data_processing_immediate(cpu, opcode),
        0b101 => execute_branch(cpu, opcode, fetch_pc),
        _ => Err(CpuError::ArmNotImplemented(opcode)),
    }
}

fn execute_data_processing_immediate(cpu: &mut Cpu, opcode: u32) -> Result<u32, CpuError> {
    let opcode_id = (opcode >> 21) & 0xF;
    let set_flags = (opcode & (1 << 20)) != 0;
    let src_index = ((opcode >> 16) & 0xF) as usize;
    let dst_index = ((opcode >> 12) & 0xF) as usize;
    let rotate = ((opcode >> 8) & 0xF) * 2;
    let immediate = opcode & 0xFF;

    if rotate != 0 {
        return Err(CpuError::ArmNotImplemented(opcode));
    }

    let operand = immediate;
    match opcode_id {
        0b1101 => {
            cpu.registers_mut().set(dst_index, operand);
            if set_flags {
                let cpsr_mut = cpu.registers_mut().cpsr_mut();
                cpsr_mut.set_nz(operand);
            }
            Ok(1)
        }
        0b0100 => {
            let lhs = cpu.registers().get(src_index);
            let (sum, carry, overflow) = add_with_carry(lhs, operand, false);
            cpu.registers_mut().set(dst_index, sum);
            if set_flags {
                let cpsr_mut = cpu.registers_mut().cpsr_mut();
                cpsr_mut.set_nz(sum);
                cpsr_mut.set_carry(carry);
                cpsr_mut.set_overflow(overflow);
            }
            Ok(1)
        }
        0b0010 => {
            let lhs = cpu.registers().get(src_index);
            let (difference, carry, overflow) = add_with_carry(lhs, !operand, true);
            cpu.registers_mut().set(dst_index, difference);
            if set_flags {
                let cpsr_mut = cpu.registers_mut().cpsr_mut();
                cpsr_mut.set_nz(difference);
                cpsr_mut.set_carry(carry);
                cpsr_mut.set_overflow(overflow);
            }
            Ok(1)
        }
        _ => Err(CpuError::ArmNotImplemented(opcode)),
    }
}

fn execute_branch(cpu: &mut Cpu, opcode: u32, fetch_pc: u32) -> Result<u32, CpuError> {
    let link = (opcode >> 24) & 0x1 != 0;
    if link {
        return Err(CpuError::ArmNotImplemented(opcode));
    }

    #[allow(clippy::cast_possible_wrap)]
    let shifted = ((opcode & 0x00FF_FFFF) as i32) << 2;
    let offset = (shifted << 6) >> 6;
    let base = fetch_pc.wrapping_add(8);
    let target = add_signed(base, offset);
    cpu.registers_mut().set_pc(target);
    Ok(3)
}

fn condition_passed(condition: Condition, cpu: &Cpu) -> bool {
    let flags = cpu.registers().cpsr().flags();
    match condition {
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
        Condition::Al => true,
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

fn add_signed(base: u32, offset: i32) -> u32 {
    let magnitude = offset.unsigned_abs();
    if offset.is_negative() {
        base.wrapping_sub(magnitude)
    } else {
        base.wrapping_add(magnitude)
    }
}
