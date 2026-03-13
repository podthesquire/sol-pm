use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
    system_instruction,
};

/// SPL Token Mint account size (82 bytes).
pub const MINT_SIZE: usize = 82;

/// SPL Token Account size (165 bytes).
pub const TOKEN_ACCOUNT_SIZE: usize = 165;

/// Create a PDA account and initialize it as an SPL Token mint.
///
/// Uses `InitializeMint2` (index 20) which does not require the Rent sysvar account.
pub fn create_and_init_mint<'info>(
    payer: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    authority: &Pubkey,
    decimals: u8,
    token_program: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(MINT_SIZE);

    invoke_signed(
        &system_instruction::create_account(
            payer.key,
            mint.key,
            lamports,
            MINT_SIZE as u64,
            token_program.key,
        ),
        &[payer.clone(), mint.clone(), system_program.clone()],
        signer_seeds,
    )?;

    // InitializeMint2: [20, decimals, mint_authority(32), COption<Pubkey> freeze_authority(4+32)]
    let mut data = Vec::with_capacity(70);
    data.push(20); // InitializeMint2
    data.push(decimals);
    data.extend_from_slice(authority.as_ref());
    data.extend_from_slice(&[0u8; 36]); // COption::None for freeze authority

    invoke_signed(
        &Instruction {
            program_id: *token_program.key,
            accounts: vec![AccountMeta::new(*mint.key, false)],
            data,
        },
        &[mint.clone(), token_program.clone()],
        &[],
    )?;

    Ok(())
}

/// Create a PDA account and initialize it as an SPL Token account.
///
/// Uses `InitializeAccount3` (index 18) which does not require the Rent sysvar account.
pub fn create_and_init_token_account<'info>(
    payer: &AccountInfo<'info>,
    account: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    owner: &Pubkey,
    token_program: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(TOKEN_ACCOUNT_SIZE);

    invoke_signed(
        &system_instruction::create_account(
            payer.key,
            account.key,
            lamports,
            TOKEN_ACCOUNT_SIZE as u64,
            token_program.key,
        ),
        &[payer.clone(), account.clone(), system_program.clone()],
        signer_seeds,
    )?;

    // InitializeAccount3: [18, owner(32)]
    let mut data = Vec::with_capacity(33);
    data.push(18); // InitializeAccount3
    data.extend_from_slice(owner.as_ref());

    invoke_signed(
        &Instruction {
            program_id: *token_program.key,
            accounts: vec![
                AccountMeta::new(*account.key, false),
                AccountMeta::new_readonly(*mint.key, false),
            ],
            data,
        },
        &[account.clone(), mint.clone(), token_program.clone()],
        &[],
    )?;

    Ok(())
}
