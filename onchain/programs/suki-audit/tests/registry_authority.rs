use anchor_lang::{
    solana_program::{account_info::AccountInfo, entrypoint::ProgramResult, pubkey::Pubkey},
    AccountDeserialize, AccountSerialize, InstructionData, ToAccountMetas,
};
use solana_program_test::{processor, ProgramTest, ProgramTestContext};
use solana_sdk::{
    account::Account,
    instruction::Instruction,
    rent::Rent,
    signature::{Keypair, Signer},
    system_instruction, system_program,
    transaction::Transaction,
};
use std::error::Error;
use suki_audit::{accounts, instruction, AuditRegistry, ID, INITIAL_AUTHORITY};

const REGISTRY_SEED: &[u8] = b"suki_audit_registry";

fn registry_address(app_id: &[u8; 32]) -> (solana_sdk::pubkey::Pubkey, u8) {
    solana_sdk::pubkey::Pubkey::find_program_address(&[REGISTRY_SEED, app_id], &ID)
}

fn initialized_registry_account(
    app_id: [u8; 32],
    authority: solana_sdk::pubkey::Pubkey,
    bump: u8,
) -> Result<Account, Box<dyn Error>> {
    let mut data = Vec::new();
    AuditRegistry {
        app_id,
        authority,
        next_sequence: 0,
        latest_root: [0; 32],
        bump,
    }
    .try_serialize(&mut data)?;

    Ok(Account {
        lamports: Rent::default().minimum_balance(data.len()),
        data,
        owner: ID,
        executable: false,
        rent_epoch: 0,
    })
}

fn process_instruction<'a, 'b, 'c, 'd>(
    program_id: &'a Pubkey,
    accounts: &'b [AccountInfo<'c>],
    instruction_data: &'d [u8],
) -> ProgramResult {
    // Anchor ties the account-slice borrow to the AccountInfo data lifetime.
    // ProgramTest keeps the account infos valid for this synchronous invocation.
    // SAFETY: entry() processes the slice synchronously and does not retain it.
    let accounts: &'c [AccountInfo<'c>] = unsafe { std::mem::transmute(accounts) };
    suki_audit::entry(program_id, accounts, instruction_data)
}

fn program_test() -> ProgramTest {
    ProgramTest::new("suki_audit", ID, processor!(process_instruction))
}

fn initialize_instruction(app_id: [u8; 32], authority: solana_sdk::pubkey::Pubkey) -> Instruction {
    let (registry, _) = registry_address(&app_id);
    Instruction {
        program_id: ID,
        accounts: accounts::InitializeRegistry {
            registry,
            authority,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
        data: instruction::InitializeRegistry { app_id }.data(),
    }
}

async fn submit(
    context: &mut ProgramTestContext,
    instruction: Instruction,
    additional_signers: &[&Keypair],
) -> Result<(), Box<dyn Error>> {
    let payer = context.payer.pubkey();
    let blockhash = context.last_blockhash;
    let mut signers = vec![&context.payer];
    signers.extend_from_slice(additional_signers);
    let transaction =
        Transaction::new_signed_with_payer(&[instruction], Some(&payer), &signers, blockhash);
    context
        .banks_client
        .process_transaction(transaction)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires SUKI_AUTHORITY_KEYPAIR pointing to the local initializer keypair"]
async fn configured_initializer_can_initialize_registry_only_once() -> Result<(), Box<dyn Error>> {
    let path = std::env::var("SUKI_AUTHORITY_KEYPAIR")?;
    let authority = solana_sdk::signature::read_keypair_file(path)?;
    assert_eq!(authority.pubkey(), INITIAL_AUTHORITY);

    let mut context = program_test().start_with_context().await;
    let funding =
        system_instruction::transfer(&context.payer.pubkey(), &authority.pubkey(), 1_000_000_000);
    submit(&mut context, funding, &[]).await?;

    let app_id = [14; 32];
    let initialize = initialize_instruction(app_id, authority.pubkey());
    submit(&mut context, initialize.clone(), &[&authority]).await?;

    let account = context
        .banks_client
        .get_account(registry_address(&app_id).0)
        .await?
        .ok_or("registry account missing after authorized initialization")?;
    let mut data = account.data.as_slice();
    let stored = AuditRegistry::try_deserialize(&mut data)?;
    assert_eq!(stored.authority, INITIAL_AUTHORITY);

    assert!(submit(&mut context, initialize, &[&authority])
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
async fn unauthorized_signer_cannot_initialize_registry() -> Result<(), Box<dyn Error>> {
    let mut context = program_test().start_with_context().await;
    let app_id = [11; 32];
    let payer = context.payer.pubkey();
    let instruction = initialize_instruction(app_id, payer);

    assert!(submit(&mut context, instruction, &[]).await.is_err());
    Ok(())
}

#[tokio::test]
async fn existing_registry_cannot_be_initialized_again() -> Result<(), Box<dyn Error>> {
    let app_id = [12; 32];
    let (registry, bump) = registry_address(&app_id);
    let mut test = program_test();
    test.add_account(
        registry,
        initialized_registry_account(app_id, INITIAL_AUTHORITY, bump)?,
    );
    let mut context = test.start_with_context().await;
    let payer = context.payer.pubkey();
    let instruction = initialize_instruction(app_id, payer);

    assert!(submit(&mut context, instruction, &[]).await.is_err());
    Ok(())
}

#[tokio::test]
async fn only_current_authority_can_rotate_registry_authority() -> Result<(), Box<dyn Error>> {
    let app_id = [13; 32];
    let (registry, bump) = registry_address(&app_id);
    let current_authority = Keypair::new();
    let replacement_authority = Keypair::new();
    let unauthorized_signer = Keypair::new();
    let mut test = program_test();
    test.add_account(
        registry,
        initialized_registry_account(app_id, current_authority.pubkey(), bump)?,
    );
    let mut context = test.start_with_context().await;

    let rotation = Instruction {
        program_id: ID,
        accounts: accounts::RotateAuthority {
            registry,
            authority: unauthorized_signer.pubkey(),
        }
        .to_account_metas(None),
        data: instruction::RotateAuthority {
            new_authority: replacement_authority.pubkey(),
        }
        .data(),
    };
    assert!(submit(&mut context, rotation, &[&unauthorized_signer])
        .await
        .is_err());

    let rotation = Instruction {
        program_id: ID,
        accounts: accounts::RotateAuthority {
            registry,
            authority: current_authority.pubkey(),
        }
        .to_account_metas(None),
        data: instruction::RotateAuthority {
            new_authority: replacement_authority.pubkey(),
        }
        .data(),
    };
    submit(&mut context, rotation, &[&current_authority]).await?;

    let account = context
        .banks_client
        .get_account(registry)
        .await?
        .ok_or("registry account missing after authority rotation")?;
    let mut data = account.data.as_slice();
    let stored = AuditRegistry::try_deserialize(&mut data)?;
    assert_eq!(stored.authority, replacement_authority.pubkey());
    Ok(())
}
