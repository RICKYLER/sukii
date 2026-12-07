use anchor_lang::prelude::*;

declare_id!("9y9LBLNuQ9kjCaLEkQqAx8RUFvYDHWwzMTDU3nde4J4H");

/// Only this signer may create a registry PDA for the first time.
pub const INITIAL_AUTHORITY: Pubkey = pubkey!("7uap5HSogf7jm6zjX2ZBBHuWRe41DkA1tcBVs1bQDMh");

const REGISTRY_SEED: &[u8] = b"suki_audit_registry";
const BATCH_SEED: &[u8] = b"suki_audit_batch";
const MAX_EVENTS_PER_BATCH: u32 = 10_000;

#[program]
pub mod suki_audit {
    use super::*;

    pub fn initialize_registry(ctx: Context<InitializeRegistry>, app_id: [u8; 32]) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        registry.app_id = app_id;
        registry.authority = ctx.accounts.authority.key();
        registry.next_sequence = 0;
        registry.latest_root = [0; 32];
        registry.bump = ctx.bumps.registry;

        emit!(RegistryInitialized {
            app_id,
            authority: registry.authority,
        });

        Ok(())
    }

    pub fn anchor_batch(ctx: Context<AnchorBatch>, args: AnchorBatchArgs) -> Result<()> {
        let AnchorBatchArgs {
            app_id,
            sequence,
            batch_id,
            merkle_root,
            previous_root,
            event_count,
            schema_version,
        } = args;
        require!(merkle_root != [0; 32], AuditError::ZeroMerkleRoot);
        require!(event_count > 0, AuditError::EmptyBatch);
        require!(
            event_count <= MAX_EVENTS_PER_BATCH,
            AuditError::BatchTooLarge
        );
        require!(schema_version > 0, AuditError::InvalidSchemaVersion);

        let registry = &mut ctx.accounts.registry;
        require_keys_eq!(
            registry.authority,
            ctx.accounts.authority.key(),
            AuditError::Unauthorized
        );
        require!(registry.app_id == app_id, AuditError::InvalidAppId);
        require!(
            sequence == registry.next_sequence,
            AuditError::InvalidSequence
        );
        require!(
            previous_root == registry.latest_root,
            AuditError::PreviousRootMismatch
        );

        let clock = Clock::get()?;
        let batch = &mut ctx.accounts.batch;
        batch.app_id = app_id;
        batch.sequence = sequence;
        batch.batch_id = batch_id;
        batch.merkle_root = merkle_root;
        batch.previous_root = previous_root;
        batch.event_count = event_count;
        batch.schema_version = schema_version;
        batch.authority = ctx.accounts.authority.key();
        batch.recorded_at = clock.unix_timestamp;
        batch.recorded_slot = clock.slot;
        batch.bump = ctx.bumps.batch;

        registry.next_sequence = sequence
            .checked_add(1)
            .ok_or(AuditError::SequenceOverflow)?;
        registry.latest_root = merkle_root;

        emit!(BatchAnchored {
            app_id,
            sequence,
            batch_id,
            merkle_root,
            event_count,
            recorded_slot: clock.slot,
        });

        Ok(())
    }

    pub fn rotate_authority(ctx: Context<RotateAuthority>, new_authority: Pubkey) -> Result<()> {
        require!(
            new_authority != Pubkey::default(),
            AuditError::InvalidAuthority
        );

        let registry = &mut ctx.accounts.registry;
        let previous_authority = registry.authority;
        registry.authority = new_authority;

        emit!(AuthorityRotated {
            app_id: registry.app_id,
            previous_authority,
            new_authority,
        });

        Ok(())
    }
}

#[derive(Accounts)]
#[instruction(app_id: [u8; 32])]
pub struct InitializeRegistry<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + AuditRegistry::INIT_SPACE,
        seeds = [REGISTRY_SEED, args.app_id.as_ref()],
        bump
    )]
    pub registry: Account<'info, AuditRegistry>,
    #[account(mut, address = INITIAL_AUTHORITY @ AuditError::Unauthorized)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct AnchorBatchArgs {
    pub app_id: [u8; 32],
    pub sequence: u64,
    pub batch_id: [u8; 32],
    pub merkle_root: [u8; 32],
    pub previous_root: [u8; 32],
    pub event_count: u32,
    pub schema_version: u16,
}

#[derive(Accounts)]
#[instruction(args: AnchorBatchArgs)]
pub struct AnchorBatch<'info> {
    #[account(
        mut,
        seeds = [REGISTRY_SEED, args.app_id.as_ref()],
        bump = registry.bump,
        has_one = authority @ AuditError::Unauthorized
    )]
    pub registry: Account<'info, AuditRegistry>,
    #[account(
        init,
        payer = authority,
        space = 8 + AuditBatch::INIT_SPACE,
        seeds = [BATCH_SEED, registry.key().as_ref(), &args.sequence.to_le_bytes()],
        bump
    )]
    pub batch: Account<'info, AuditBatch>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RotateAuthority<'info> {
    #[account(
        mut,
        seeds = [REGISTRY_SEED, registry.app_id.as_ref()],
        bump = registry.bump,
        has_one = authority @ AuditError::Unauthorized
    )]
    pub registry: Account<'info, AuditRegistry>,
    pub authority: Signer<'info>,
}

#[account]
#[derive(InitSpace)]
pub struct AuditRegistry {
    pub app_id: [u8; 32],
    pub authority: Pubkey,
    pub next_sequence: u64,
    pub latest_root: [u8; 32],
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct AuditBatch {
    pub app_id: [u8; 32],
    pub sequence: u64,
    pub batch_id: [u8; 32],
    pub merkle_root: [u8; 32],
    pub previous_root: [u8; 32],
    pub event_count: u32,
    pub schema_version: u16,
    pub authority: Pubkey,
    pub recorded_at: i64,
    pub recorded_slot: u64,
    pub bump: u8,
}

#[event]
pub struct RegistryInitialized {
    pub app_id: [u8; 32],
    pub authority: Pubkey,
}

#[event]
pub struct BatchAnchored {
    pub app_id: [u8; 32],
    pub sequence: u64,
    pub batch_id: [u8; 32],
    pub merkle_root: [u8; 32],
    pub event_count: u32,
    pub recorded_slot: u64,
}

#[event]
pub struct AuthorityRotated {
    pub app_id: [u8; 32],
    pub previous_authority: Pubkey,
    pub new_authority: Pubkey,
}

#[error_code]
pub enum AuditError {
    #[msg("The caller is not the authorized audit submitter.")]
    Unauthorized,
    #[msg("The supplied application identifier does not match the registry.")]
    InvalidAppId,
    #[msg("The batch sequence is not the next expected sequence.")]
    InvalidSequence,
    #[msg("The previous Merkle root does not match the registry head.")]
    PreviousRootMismatch,
    #[msg("The Merkle root must not be zero.")]
    ZeroMerkleRoot,
    #[msg("A batch must contain at least one event.")]
    EmptyBatch,
    #[msg("The batch exceeds the maximum supported event count.")]
    BatchTooLarge,
    #[msg("The schema version must be greater than zero.")]
    InvalidSchemaVersion,
    #[msg("The batch sequence overflowed.")]
    SequenceOverflow,
    #[msg("The new authority must not be the default public key.")]
    InvalidAuthority,
}
