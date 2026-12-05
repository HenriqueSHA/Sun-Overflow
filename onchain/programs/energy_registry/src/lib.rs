//! energy_registry: anchors Merkle roots of energy-meter reading batches.
//!
//! Only a summary of each batch goes on-chain (Merkle root, period, energy,
//! reading count). The readings themselves stay in the backend database; anyone
//! can check that a reading belongs to a batch with a Merkle proof against the
//! root stored in the `Batch` account.
use anchor_lang::prelude::*;

declare_id!("2scb9PfK91g33FRQEBg4MFJUzkpKmTijdKegf3m9vzmb");

pub const REGISTRY_SEED: &[u8] = b"registry";
pub const DEVICE_SEED: &[u8] = b"device";
pub const BATCH_SEED: &[u8] = b"batch";
pub const MAX_ATTESTORS: usize = 5;
pub const MAX_DEVICE_ID_LEN: usize = 32;

#[program]
pub mod energy_registry {
    use super::*;

    /// Creates the global registry. The signer becomes its authority.
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        registry.authority = ctx.accounts.authority.key();
        registry.attestors = Vec::new();
        registry.bump = ctx.bumps.registry;
        Ok(())
    }

    /// Allows or revokes a key (e.g. the backend keypair) to anchor batches.
    pub fn set_attestor(ctx: Context<SetAttestor>, attestor: Pubkey, allowed: bool) -> Result<()> {
        let attestors = &mut ctx.accounts.registry.attestors;
        let position = attestors.iter().position(|k| *k == attestor);
        match (allowed, position) {
            (true, None) => {
                require!(attestors.len() < MAX_ATTESTORS, RegistryError::TooManyAttestors);
                attestors.push(attestor);
            }
            (false, Some(i)) => {
                attestors.swap_remove(i);
            }
            _ => {} // already in the requested state
        }
        emit!(AttestorUpdated { attestor, allowed });
        Ok(())
    }

    /// Registers an authorized meter (ESP32 + PZEM-004T).
    pub fn register_device(ctx: Context<RegisterDevice>, device_id: String) -> Result<()> {
        require!(
            !device_id.is_empty() && device_id.len() <= MAX_DEVICE_ID_LEN,
            RegistryError::InvalidDeviceId
        );
        let device = &mut ctx.accounts.device;
        device.registry = ctx.accounts.registry.key();
        device.device_id = device_id.clone();
        device.last_end_ts = 0;
        device.batch_count = 0;
        device.total_mwh = 0;
        device.total_readings = 0;
        device.bump = ctx.bumps.device;
        emit!(DeviceRegistered { device: device.key(), device_id });
        Ok(())
    }

    /// Anchors one closed batch of readings for a device.
    ///
    /// Rejects periods that start before the end of the previous batch, so the
    /// same energy can never be counted twice.
    pub fn anchor_batch(
        ctx: Context<AnchorBatch>,
        merkle_root: [u8; 32],
        start_ts: i64,
        end_ts: i64,
        energy_mwh: u64,
        reading_count: u32,
    ) -> Result<()> {
        let attestor = ctx.accounts.attestor.key();
        require!(
            ctx.accounts.registry.attestors.contains(&attestor),
            RegistryError::UnauthorizedAttestor
        );
        require!(end_ts > start_ts, RegistryError::InvalidPeriod);
        require!(reading_count > 0, RegistryError::EmptyBatch);
        require!(merkle_root != [0u8; 32], RegistryError::EmptyRoot);
        let now = Clock::get()?.unix_timestamp;
        // Small tolerance for clock drift between the meter (NTP) and the cluster.
        require!(end_ts <= now + 300, RegistryError::PeriodInFuture);

        let device = &mut ctx.accounts.device;
        require!(start_ts >= device.last_end_ts, RegistryError::OverlappingPeriod);

        let index = device.batch_count;
        let batch = &mut ctx.accounts.batch;
        batch.device = device.key();
        batch.index = index;
        batch.merkle_root = merkle_root;
        batch.start_ts = start_ts;
        batch.end_ts = end_ts;
        batch.energy_mwh = energy_mwh;
        batch.reading_count = reading_count;
        batch.attestor = attestor;
        batch.anchored_at = now;
        batch.bump = ctx.bumps.batch;

        device.last_end_ts = end_ts;
        device.batch_count = index.checked_add(1).ok_or(RegistryError::Overflow)?;
        device.total_mwh = device
            .total_mwh
            .checked_add(energy_mwh)
            .ok_or(RegistryError::Overflow)?;
        device.total_readings = device
            .total_readings
            .checked_add(reading_count as u64)
            .ok_or(RegistryError::Overflow)?;

        emit!(BatchAnchored {
            device: device.key(),
            batch: batch.key(),
            index,
            merkle_root,
            start_ts,
            end_ts,
            energy_mwh,
            reading_count,
        });
        Ok(())
    }
}

// ---------------------------------------------------------------- accounts

#[account]
#[derive(InitSpace)]
pub struct Registry {
    pub authority: Pubkey,
    #[max_len(MAX_ATTESTORS)]
    pub attestors: Vec<Pubkey>,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Device {
    pub registry: Pubkey,
    #[max_len(MAX_DEVICE_ID_LEN)]
    pub device_id: String,
    /// End of the last anchored batch (unix seconds). Next batch must start at or after it.
    pub last_end_ts: i64,
    pub batch_count: u64,
    /// Total energy anchored so far, in milliwatt-hours.
    pub total_mwh: u64,
    pub total_readings: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Batch {
    pub device: Pubkey,
    pub index: u64,
    /// SHA-256 Merkle root of the raw reading payloads in this batch.
    pub merkle_root: [u8; 32],
    pub start_ts: i64,
    pub end_ts: i64,
    /// Energy in the period, in milliwatt-hours (1 kWh = 1_000_000 mWh).
    pub energy_mwh: u64,
    pub reading_count: u32,
    pub attestor: Pubkey,
    pub anchored_at: i64,
    pub bump: u8,
}

// ------------------------------------------------------------ instructions

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + Registry::INIT_SPACE,
        seeds = [REGISTRY_SEED],
        bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct SetAttestor<'info> {
    #[account(mut, seeds = [REGISTRY_SEED], bump = registry.bump, has_one = authority)]
    pub registry: Account<'info, Registry>,
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
#[instruction(device_id: String)]
pub struct RegisterDevice<'info> {
    #[account(seeds = [REGISTRY_SEED], bump = registry.bump, has_one = authority)]
    pub registry: Account<'info, Registry>,
    #[account(
        init,
        payer = authority,
        space = 8 + Device::INIT_SPACE,
        seeds = [DEVICE_SEED, device_id.as_bytes()],
        bump
    )]
    pub device: Account<'info, Device>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AnchorBatch<'info> {
    #[account(seeds = [REGISTRY_SEED], bump = registry.bump)]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [DEVICE_SEED, device.device_id.as_bytes()],
        bump = device.bump,
        has_one = registry
    )]
    pub device: Account<'info, Device>,
    #[account(
        init,
        payer = attestor,
        space = 8 + Batch::INIT_SPACE,
        seeds = [BATCH_SEED, device.key().as_ref(), &device.batch_count.to_le_bytes()],
        bump
    )]
    pub batch: Account<'info, Batch>,
    #[account(mut)]
    pub attestor: Signer<'info>,
    pub system_program: Program<'info, System>,
}

// ------------------------------------------------------------------ events

#[event]
pub struct AttestorUpdated {
    pub attestor: Pubkey,
    pub allowed: bool,
}

#[event]
pub struct DeviceRegistered {
    pub device: Pubkey,
    pub device_id: String,
}

#[event]
pub struct BatchAnchored {
    pub device: Pubkey,
    pub batch: Pubkey,
    pub index: u64,
    pub merkle_root: [u8; 32],
    pub start_ts: i64,
    pub end_ts: i64,
    pub energy_mwh: u64,
    pub reading_count: u32,
}

// ------------------------------------------------------------------ errors

#[error_code]
pub enum RegistryError {
    #[msg("Attestor list is full")]
    TooManyAttestors,
    #[msg("Device id must have 1 to 32 bytes")]
    InvalidDeviceId,
    #[msg("Signer is not an authorized attestor")]
    UnauthorizedAttestor,
    #[msg("end_ts must be greater than start_ts")]
    InvalidPeriod,
    #[msg("Batch must contain at least one reading")]
    EmptyBatch,
    #[msg("Merkle root cannot be all zeros")]
    EmptyRoot,
    #[msg("Batch period ends in the future")]
    PeriodInFuture,
    #[msg("Batch period overlaps an already anchored batch")]
    OverlappingPeriod,
    #[msg("Arithmetic overflow")]
    Overflow,
}
