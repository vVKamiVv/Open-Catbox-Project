mod into_runtime_form;

pub use into_runtime_form::*;
use smallvec::SmallVec;
use tracing::warn;

use crate::format::scenario::{
    instruction_elements::{
        CodeAddress, FromNumber, NumberSpec, Register, RegisterRepr, UntypedNumberSpec,
    },
    instructions::{BinaryOperationType, Expression, ExpressionTerm, JumpCond, JumpCondType},
};

/// Contains the full VM state
///
/// It consists of a memory, two stacks (call and data)
pub struct VmCtx {
    /// Memory (aka registers I guess)
    regular_registers: [i32; 0x1000],
    /// Call stack
    ///
    /// Stores the return address for each call instruction
    ///
    /// Also [push](super::Instruction::push) uses this stack for some reason
    call_stack: Vec<CodeAddress>,
    /// Data stack
    ///
    /// Stores the arguments for each call instruction
    ///
    /// Can be addressed via [Register] with value > 0x1000
    ///
    /// Also called mem3 in ShinDataUtil
    arguments_stack: Vec<SmallVec<i32, 6>>,
    /// PRNG state, updated on each instruction executed
    prng_state: u32,
}

#[inline]
fn bool(v: i32) -> bool {
    v != 0
}

#[inline]
fn unbool(v: bool) -> i32 {
    if v {
        -1
    } else {
        0
    }
}

/// A turn in thousandths to radians, as the original's SIN/COS/TAN terms (`0x71000ec780` terms 0x1b-0x1d)
#[inline]
fn angle(v: i32) -> f32 {
    (v % 1000) as f32 * 0.001 * 6.2831855
}

#[inline]
fn unreal(v: f32) -> i32 {
    (v * 1000.0) as i32
}

impl VmCtx {
    pub fn new(init_val: i32, random_seed: u32) -> Self {
        let mut memory = [0; 0x1000];
        memory[0] = init_val;

        Self {
            regular_registers: memory,
            call_stack: Vec::new(),
            arguments_stack: Vec::new(),
            prng_state: random_seed,
        }
    }

    pub(super) fn get_prng_state(&self) -> u32 {
        self.prng_state
    }

    /// Get the value from memory
    ///
    /// The address can be a stack offset (mem3) or main memory address (mem1)
    #[inline]
    pub fn read_register(&self, register: Register) -> i32 {
        match register.repr() {
            RegisterRepr::Argument(index) => {
                let frame = self
                    .arguments_stack
                    .last()
                    .expect("Attempt to read argument on empty stack");
                frame[index as usize]
            }
            RegisterRepr::Regular(index) => self.regular_registers[index as usize],
        }
    }

    /// Set a memory address to a value
    ///
    /// The address can be a stack offset (mem3) or main memory address (mem1)
    #[inline]
    pub fn write_register(&mut self, register: Register, val: i32) {
        match register.repr() {
            RegisterRepr::Argument(index) => {
                let frame = self
                    .arguments_stack
                    .last_mut()
                    .expect("Attempt to write argument on empty stack");
                frame[index as usize] = val;
            }
            RegisterRepr::Regular(index) => self.regular_registers[index as usize] = val,
        }
    }

    /// Read NumberSpec from memory (or return the constant value)
    #[inline]
    pub fn get_number<T: FromNumber>(&self, number: NumberSpec<T>) -> T {
        let value = match number.into_untyped() {
            UntypedNumberSpec::Constant(c) => c,
            UntypedNumberSpec::Register(addr) => self.read_register(addr),
        };
        T::from_number(value)
    }

    /// Evaluate jump condition in this context
    pub fn compute_jump_condition(&self, cond: JumpCond, left: i32, right: i32) -> bool {
        let result = match cond.condition {
            JumpCondType::Equal => left == right,
            JumpCondType::NotEqual => left != right,
            JumpCondType::GreaterOrEqual => left >= right,
            JumpCondType::Greater => left > right,
            JumpCondType::LessOrEqual => left <= right,
            JumpCondType::Less => left < right,
            JumpCondType::BitwiseAndNotZero => (left & right) != 0,
            JumpCondType::BitSet => (left & 1i32.wrapping_shl(right as u32)) != 0,
        };

        if cond.is_negated {
            !result
        } else {
            result
        }
    }

    pub fn push_code_stack(&mut self, addr: CodeAddress) {
        self.call_stack.push(addr);
    }

    pub fn pop_code_stack(&mut self) -> CodeAddress {
        self.call_stack.pop().unwrap()
    }

    pub fn push_data_stack_frame(&mut self, val: &[i32]) {
        self.arguments_stack.push(SmallVec::from_slice(val));
    }

    pub fn pop_data_stack_frame(&mut self) {
        self.arguments_stack.pop().unwrap();
    }

    /// Evaluate a RPN expression in this context
    pub fn evaluate_expression(&self, expr: &Expression) -> i32 {
        let mut stack = SmallVec::<i32, 16>::new();
        for term in expr.iter() {
            match term {
                &ExpressionTerm::Push(v) => stack.push(self.get_number(v)),
                ExpressionTerm::Add => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.wrapping_add(right));
                }
                ExpressionTerm::Subtract => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.wrapping_sub(right));
                }
                ExpressionTerm::Multiply => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.wrapping_mul(right));
                }
                ExpressionTerm::Divide => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(if right != 0 {
                        left.wrapping_div(right)
                    } else {
                        0
                    });
                }
                ExpressionTerm::Modulo => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    let div = if right != 0 {
                        left.wrapping_div(right)
                    } else {
                        0
                    };
                    stack.push(left.wrapping_sub(div.wrapping_mul(right)));
                }
                ExpressionTerm::ShiftLeft => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.wrapping_shl(right as u32));
                }
                ExpressionTerm::ShiftRight => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.wrapping_shr(right as u32));
                }
                ExpressionTerm::BitwiseAnd => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left & right);
                }
                ExpressionTerm::BitwiseOr => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left | right);
                }
                ExpressionTerm::BitwiseXor => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left ^ right);
                }
                ExpressionTerm::Negate => {
                    let val = stack.pop().unwrap();
                    stack.push(val.wrapping_neg());
                }
                ExpressionTerm::BitwiseNot => {
                    let val = stack.pop().unwrap();
                    stack.push(!val);
                }
                ExpressionTerm::Abs => {
                    let val = stack.pop().unwrap();
                    stack.push(val.wrapping_abs());
                }
                ExpressionTerm::CmpEqual => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left == right));
                }
                ExpressionTerm::CmpNotEqual => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left != right));
                }
                ExpressionTerm::CmpGreater => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left > right));
                }
                ExpressionTerm::CmpGreaterOrEqual => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left >= right));
                }
                ExpressionTerm::CmpLessOrEqual => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left <= right));
                }
                ExpressionTerm::CmpLess => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(left < right));
                }
                ExpressionTerm::CmpZero => {
                    let val = stack.pop().unwrap();
                    stack.push(unbool(val == 0));
                }
                ExpressionTerm::CmpNotZero => {
                    let val = stack.pop().unwrap();
                    stack.push(unbool(val != 0));
                }
                ExpressionTerm::LogicalAnd => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(bool(left) && bool(right)));
                }
                ExpressionTerm::LogicalOr => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(unbool(bool(left) || bool(right)));
                }
                ExpressionTerm::Select => {
                    let cond = stack.pop().unwrap();
                    let true_val = stack.pop().unwrap();
                    let false_val = stack.pop().unwrap();
                    stack.push(if bool(cond) { true_val } else { false_val });
                }
                ExpressionTerm::MultiplyReal => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    // the original: a wrapping 32-bit product, then a signed division (the expression evaluator's term 0x19)
                    stack.push(left.wrapping_mul(right) / 1000);
                }
                ExpressionTerm::DivideReal => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    // the original: 0 for a zero divisor, else a wrapping product by 1000 divided (term 0x1a)
                    stack.push(if right != 0 {
                        left.wrapping_mul(1000).wrapping_div(right)
                    } else {
                        0
                    });
                }
                ExpressionTerm::Sin => {
                    let val = stack.pop().unwrap();
                    stack.push(unreal(angle(val).sin()));
                }
                ExpressionTerm::Cos => {
                    let val = stack.pop().unwrap();
                    stack.push(unreal(angle(val).cos()));
                }
                ExpressionTerm::Tan => {
                    let val = stack.pop().unwrap();
                    stack.push(unreal(angle(val).tan()));
                }
                ExpressionTerm::Min => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.min(right));
                }
                ExpressionTerm::Max => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left.max(right));
                }
            }
        }
        if stack.len() != 1 {
            warn!("Expression did not evaluate to a single value");
        }

        stack.pop().unwrap()
    }

    pub fn evaluate_binary_operation(&self, ty: BinaryOperationType, left: i32, right: i32) -> i32 {
        match ty {
            BinaryOperationType::MovRight => right,
            BinaryOperationType::Zero => 0,
            // 32-bit wrapping arithmetic, shifts by the low 5 bits, as the original (`0x71000ec480`)
            BinaryOperationType::Add => left.wrapping_add(right),
            BinaryOperationType::Subtract => left.wrapping_sub(right),
            BinaryOperationType::Multiply => left.wrapping_mul(right),
            BinaryOperationType::Divide => {
                if right != 0 {
                    left.wrapping_div(right)
                } else {
                    0
                }
            }
            BinaryOperationType::Modulo => {
                let div = if right != 0 {
                    left.wrapping_div(right)
                } else {
                    0
                };
                left.wrapping_sub(div.wrapping_mul(right))
            }
            BinaryOperationType::BitwiseAnd => left & right,
            BinaryOperationType::BitwiseOr => left | right,
            BinaryOperationType::BitwiseXor => left ^ right,
            BinaryOperationType::LeftShift => left.wrapping_shl(right as u32),
            BinaryOperationType::RightShift => left.wrapping_shr(right as u32),
            // integer arithmetic as the original (`0x71000ec480` cases 0xc and 0xd), not through floats
            BinaryOperationType::MultiplyReal => left.wrapping_mul(right) / 1000,
            BinaryOperationType::DivideReal => {
                if right != 0 {
                    left.wrapping_mul(1000).wrapping_div(right)
                } else {
                    0
                }
            }
            BinaryOperationType::ATan2 => {
                let turns = f32::atan2(left as f32 * 0.001, right as f32 * 0.001) * 1000.0;
                (turns / 6.2831855) as i32
            }
            // a bit number past 31 leaves the value unchanged
            BinaryOperationType::SetBit if (right as u32) < 32 => left | 1 << right,
            BinaryOperationType::ClearBit if (right as u32) < 32 => left & !(1 << right),
            BinaryOperationType::SetBit | BinaryOperationType::ClearBit => left,
            BinaryOperationType::ACursedOperation => {
                // `ctz((0xffffffff << R) & L)`, -1 when no bit is set
                let tz = (left & (-1i32).wrapping_shl(right as u32)).trailing_zeros();
                if tz > 31 { -1 } else { tz as i32 }
            }
        }
    }

    /// Update the PRNG state.
    /// This is called after each instruction is executed.
    pub fn update_prng(&mut self) {
        self.prng_state = self.prng_state.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
    }

    /// Generate a random number in the range [a, b]
    ///
    /// This is called by the `rand` instruction
    ///
    /// The PRNG state is **NOT** updated after this call
    ///
    /// (it is updated by AdvVm via [Self::update_prng] after each the instruction is executed)
    pub fn run_prng(&self, a: i32, b: i32) -> i32 {
        let state = self.prng_state;

        if a == b {
            a
        } else {
            // `0x71000ed3c0`: the top 24 bits of the state scale the interval size (a 64-bit product)
            let interval_size = (a as i64 - b as i64).abs() + 1;
            let amplitude = (interval_size * (state >> 8) as i64) >> 24;

            a.min(b).wrapping_add(amplitude as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::VmCtx;

    #[test]
    fn binary_operations_wrap_like_the_original() {
        use crate::format::scenario::instructions::BinaryOperationType as Op;
        let ctx = VmCtx::new(0, 0);
        let op = |ty, left, right| ctx.evaluate_binary_operation(ty, left, right);
        assert_eq!(op(Op::Add, i32::MAX, 1), i32::MIN);
        assert_eq!(op(Op::Divide, i32::MIN, -1), i32::MIN);
        assert_eq!(op(Op::Modulo, i32::MIN, -1), 0);
        // shifts by the low 5 bits
        assert_eq!(op(Op::LeftShift, 1, 33), 2);
        assert_eq!(op(Op::RightShift, -8, -31), -4);
        // a bit number past 31 changes nothing
        assert_eq!(op(Op::SetBit, 5, 32), 5);
        assert_eq!(op(Op::ClearBit, 5, -1), 5);
        assert_eq!(op(Op::SetBit, 0, 31), i32::MIN);
        // the lowest set bit at or above R; none: -1
        assert_eq!(op(Op::ACursedOperation, 0b1010_0000, 6), 7);
        assert_eq!(op(Op::ACursedOperation, 0b1010_0000, 8), -1);
    }

    #[test]
    fn rnd_scales_the_top_24_bits_of_the_state() {
        let ctx = |state| VmCtx::new(0, state);
        // the state's top 24 bits as a fraction of the interval, rounded down
        assert_eq!(ctx(0).run_prng(3, 7), 3);
        assert_eq!(ctx(u32::MAX).run_prng(3, 7), 7);
        assert_eq!(ctx(0x8000_0000).run_prng(7, 3), 5);
        assert_eq!(ctx(0x1234_5678).run_prng(5, 5), 5);
        // a 32-bit add, as the original's, wraps
        assert_eq!(ctx(u32::MAX).run_prng(i32::MIN, i32::MAX), i32::MAX - 255);
    }
}
