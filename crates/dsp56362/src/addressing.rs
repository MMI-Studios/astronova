//! Address-generation helpers.

use crate::Word24;

/// Effective-address encodings shared by several move forms.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EffectiveAddress {
    /// `(Rn)-Nn`
    PostSubtractOffset(u8),
    /// `(Rn)+Nn`
    PostAddOffset(u8),
    /// `(Rn)-`
    PostDecrement(u8),
    /// `(Rn)+`
    PostIncrement(u8),
    /// `(Rn)`
    RegisterIndirect(u8),
    /// `(Rn+Nn)`
    IndexedByOffset(u8),
    /// `-(Rn)`
    PreDecrement(u8),
    /// Absolute address extension word.
    Absolute,
    /// Immediate data extension word.
    Immediate,
    /// Reserved six-bit effective-address encoding.
    Reserved(u8),
}

impl EffectiveAddress {
    /// Decodes the six-bit `MMMRRR` effective-address field.
    #[must_use]
    pub const fn from_field(field: u8) -> Self {
        let field = field & 0x3f;
        let mode = field >> 3;
        let register = field & 0x07;
        match mode {
            0b000 => Self::PostSubtractOffset(register),
            0b001 => Self::PostAddOffset(register),
            0b010 => Self::PostDecrement(register),
            0b011 => Self::PostIncrement(register),
            0b100 => Self::RegisterIndirect(register),
            0b101 => Self::IndexedByOffset(register),
            0b110 if register == 0 => Self::Absolute,
            0b110 if register == 4 => Self::Immediate,
            0b111 => Self::PreDecrement(register),
            0b110 | 0b1000..=u8::MAX => Self::Reserved(field),
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::PostSubtractOffset(_) => "(Rn)-Nn",
            Self::PostAddOffset(_) => "(Rn)+Nn",
            Self::PostDecrement(_) => "(Rn)-",
            Self::PostIncrement(_) => "(Rn)+",
            Self::RegisterIndirect(_) => "(Rn)",
            Self::IndexedByOffset(_) => "(Rn+Nn)",
            Self::PreDecrement(_) => "-(Rn)",
            Self::Absolute => "absolute",
            Self::Immediate => "immediate",
            Self::Reserved(_) => "reserved",
        }
    }
}

/// The result of resolving an effective address.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct EffectiveAddressResolution {
    /// Effective word address before any post-update side effect.
    pub address: u32,
    /// Rn register updated by the addressing mode, if any.
    pub register_update: Option<AddressRegisterUpdate>,
}

/// A write-back to an address register caused by address generation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct AddressRegisterUpdate {
    /// Rn register index.
    pub register: u8,
    /// Raw Rn value before address generation.
    pub before: u32,
    /// Raw Rn value after address generation.
    pub after: u32,
}

/// Resolves an effective address using linear 24-bit R/N arithmetic.
#[must_use]
pub fn resolve_linear(
    mode: EffectiveAddress,
    address_registers: &mut [u32; 8],
    offset_registers: &[u32; 8],
) -> Option<EffectiveAddressResolution> {
    match mode {
        EffectiveAddress::PostSubtractOffset(register) => {
            let index = register_index(register, address_registers)?;
            let after =
                address_registers[index].wrapping_sub(offset_registers[index]) & Word24::MASK;
            resolve_post_update(register, address_registers, after)
        }
        EffectiveAddress::PostAddOffset(register) => {
            let index = register_index(register, address_registers)?;
            let after =
                address_registers[index].wrapping_add(offset_registers[index]) & Word24::MASK;
            resolve_post_update(register, address_registers, after)
        }
        EffectiveAddress::PostDecrement(register) => {
            let index = register_index(register, address_registers)?;
            let after = address_registers[index].wrapping_sub(1) & Word24::MASK;
            resolve_post_update(register, address_registers, after)
        }
        EffectiveAddress::PostIncrement(register) => {
            let index = register_index(register, address_registers)?;
            let after = address_registers[index].wrapping_add(1) & Word24::MASK;
            resolve_post_update(register, address_registers, after)
        }
        EffectiveAddress::RegisterIndirect(register) => {
            let index = register_index(register, address_registers)?;
            Some(EffectiveAddressResolution {
                address: address_registers[index] & Word24::MASK,
                register_update: None,
            })
        }
        EffectiveAddress::IndexedByOffset(register) => {
            let index = register_index(register, address_registers)?;
            Some(EffectiveAddressResolution {
                address: address_registers[index].wrapping_add(offset_registers[index])
                    & Word24::MASK,
                register_update: None,
            })
        }
        EffectiveAddress::PreDecrement(register) => {
            let index = register_index(register, address_registers)?;
            let before = address_registers[index] & Word24::MASK;
            let after = before.wrapping_sub(1) & Word24::MASK;
            address_registers[index] = after;
            Some(EffectiveAddressResolution {
                address: after,
                register_update: Some(AddressRegisterUpdate {
                    register,
                    before,
                    after,
                }),
            })
        }
        EffectiveAddress::Absolute
        | EffectiveAddress::Immediate
        | EffectiveAddress::Reserved(_) => None,
    }
}

fn resolve_post_update(
    register: u8,
    address_registers: &mut [u32; 8],
    after: u32,
) -> Option<EffectiveAddressResolution> {
    let index = register_index(register, address_registers)?;
    let before = address_registers[index] & Word24::MASK;
    address_registers[index] = after;
    Some(EffectiveAddressResolution {
        address: before,
        register_update: Some(AddressRegisterUpdate {
            register,
            before,
            after,
        }),
    })
}

fn register_index(register: u8, address_registers: &[u32; 8]) -> Option<usize> {
    let index = usize::from(register);
    (index < address_registers.len()).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::{EffectiveAddress, resolve_linear};

    #[test]
    fn decodes_effective_address_modes() {
        assert_eq!(
            EffectiveAddress::from_field(0b000_011),
            EffectiveAddress::PostSubtractOffset(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b001_011),
            EffectiveAddress::PostAddOffset(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b010_011),
            EffectiveAddress::PostDecrement(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b011_011),
            EffectiveAddress::PostIncrement(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b100_011),
            EffectiveAddress::RegisterIndirect(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b101_011),
            EffectiveAddress::IndexedByOffset(3)
        );
        assert_eq!(
            EffectiveAddress::from_field(0b110_000),
            EffectiveAddress::Absolute
        );
        assert_eq!(
            EffectiveAddress::from_field(0b110_100),
            EffectiveAddress::Immediate
        );
        assert_eq!(
            EffectiveAddress::from_field(0b111_011),
            EffectiveAddress::PreDecrement(3)
        );
    }

    #[test]
    fn resolves_post_increment_with_writeback() {
        let mut r = [0; 8];
        let n = [0; 8];
        r[2] = 0x12;

        let resolved = resolve_linear(EffectiveAddress::PostIncrement(2), &mut r, &n).unwrap();

        assert_eq!(resolved.address, 0x12);
        assert_eq!(r[2], 0x13);
        assert_eq!(resolved.register_update.unwrap().after, 0x13);
    }

    #[test]
    fn resolves_indexed_without_writeback() {
        let mut r = [0; 8];
        let mut n = [0; 8];
        r[4] = 0x10;
        n[4] = 0x05;

        let resolved = resolve_linear(EffectiveAddress::IndexedByOffset(4), &mut r, &n).unwrap();

        assert_eq!(resolved.address, 0x15);
        assert_eq!(r[4], 0x10);
        assert_eq!(resolved.register_update, None);
    }

    #[test]
    fn rejects_out_of_range_direct_register_modes() {
        let mut r = [0; 8];
        let n = [0; 8];

        assert_eq!(
            resolve_linear(EffectiveAddress::PostSubtractOffset(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::PostAddOffset(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::PostDecrement(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::PostIncrement(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::RegisterIndirect(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::IndexedByOffset(8), &mut r, &n),
            None
        );
        assert_eq!(
            resolve_linear(EffectiveAddress::PreDecrement(8), &mut r, &n),
            None
        );
    }
}
