use crate::support::program::{
    BlockchainCreateWallet, BlockchainGetCoin, BlockchainLoginWallet, CoinCreateSubwallet,
    CoinGetSubwallet, CoinLogin, ComputerFile, ComputerTouch, IncludedLibrary, LaunchOutcome,
    ObjectId, Outcome, PlayerIncludeLib, ProgramSession, ShellLaunch, WalletGetPin, WalletLogin,
};
use crate::support::{Runtime, player_name};

pub async fn create_notes(runtime: &Runtime, session: &ProgramSession) -> ObjectId {
    let home = format!("/home/{}", player_name());
    let touch_outcome = runtime
        .channel
        .send(&ComputerTouch {
            program: session.program,
            computer: session.shell,
            folder: home.as_str().into(),
            name: "notes.txt".into(),
        })
        .expect("the change is sent")
        .await
        .expect("the game server responds");

    assert!(matches!(touch_outcome, Outcome::True | Outcome::Failure(_)));

    runtime
        .channel
        .send(&ComputerFile {
            program: session.program,
            computer: session.shell,
            path: format!("{home}/notes.txt").into(),
        })
        .expect("the lookup is sent")
        .await
        .expect("the game server responds")
        .expect("the file is there")
}

pub async fn launch(runtime: &Runtime, parent: &ProgramSession, path: &str) -> LaunchOutcome {
    runtime
        .channel
        .send(&ShellLaunch {
            program: parent.program,
            shell: parent.shell,
            path: path.into(),
            params: Vec::new().into(),
            current: parent.home.clone().into(),
        })
        .expect("the launch is sent")
        .await
        .expect("the game server responds")
}

pub async fn include_metaxploit(runtime: &Runtime, session: &ProgramSession) -> ObjectId {
    let library = runtime
        .channel
        .send(&PlayerIncludeLib {
            program: session.program,
            path: "/lib/metaxploit.so".into(),
        })
        .expect("the include is sent")
        .await
        .expect("the game server responds");
    let IncludedLibrary::Metaxploit(metaxploit) = library else {
        panic!("the player has metaxploit.so");
    };

    metaxploit
}

pub async fn create_ether(runtime: &Runtime, session: &ProgramSession) -> ObjectId {
    let library = runtime
        .channel
        .send(&PlayerIncludeLib {
            program: session.program,
            path: "/lib/blockchain.so".into(),
        })
        .expect("the include is sent")
        .await
        .expect("the game server responds");
    let IncludedLibrary::Blockchain(blockchain) = library else {
        panic!("the player has blockchain.so");
    };

    runtime
        .channel
        .send(&BlockchainCreateWallet {
            program: session.program,
            blockchain,
            user: Some("test".into()),
            password: Some("test".into()),
        })
        .expect("the wallet is sent")
        .await
        .expect("the game server responds");

    let login = runtime
        .channel
        .send(&BlockchainGetCoin {
            program: session.program,
            blockchain,
            user: Some("test".into()),
            password: Some("test".into()),
            coin: Some("Ether".into()),
        })
        .expect("the login is sent")
        .await
        .expect("the game server responds");
    let CoinLogin::Coin(coin) = login else {
        panic!("test created Ether: {login:?}");
    };

    coin
}

pub async fn create_sub_wallets(
    runtime: &Runtime,
    session: &ProgramSession,
    users: &[&str],
) -> Vec<ObjectId> {
    let coin = create_ether(runtime, session).await;
    let library = runtime
        .channel
        .send(&PlayerIncludeLib {
            program: session.program,
            path: "/lib/blockchain.so".into(),
        })
        .expect("the include is sent")
        .await
        .expect("the game server responds");
    let IncludedLibrary::Blockchain(blockchain) = library else {
        panic!("the player has blockchain.so");
    };
    let login = runtime
        .channel
        .send(&BlockchainLoginWallet {
            program: session.program,
            blockchain,
            user: Some("test".into()),
            password: Some("test".into()),
        })
        .expect("the wallet login is sent")
        .await
        .expect("the game server responds");
    let WalletLogin::Wallet(wallet) = login else {
        panic!("the wallet created for Ether opens: {login:?}");
    };
    let pin = runtime
        .channel
        .send(&WalletGetPin {
            program: session.program,
            wallet,
        })
        .expect("the PIN is sent")
        .await
        .expect("the game server responds")
        .expect("the wallet has a PIN");
    let mut sub_wallets = Vec::new();

    for user in users {
        let create_outcome = runtime
            .channel
            .send(&CoinCreateSubwallet {
                program: session.program,
                coin,
                wallet: "test".into(),
                pin: pin.clone().into(),
                user: (*user).into(),
                password: "pw".into(),
            })
            .expect("the sub-wallet is sent")
            .await
            .expect("the game server responds");

        assert_eq!(
            create_outcome,
            Outcome::True,
            "{user}'s sub-wallet is created"
        );

        let sub_wallet = runtime
            .channel
            .send(&CoinGetSubwallet {
                program: session.program,
                coin,
                user: (*user).into(),
            })
            .expect("the lookup is sent")
            .await
            .expect("the game server responds")
            .expect("the sub-wallet exists");

        sub_wallets.push(sub_wallet);
    }

    sub_wallets
}
