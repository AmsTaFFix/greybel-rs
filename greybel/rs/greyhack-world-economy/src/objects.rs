use std::any::Any;

use greyhack_world_core::{Access, CoinId, ComputerId, WorldError};
use greyhack_world_programs::protocol::ObjectId;
use greyhack_world_programs::{
    Handle, ObjectClass, ObjectIdentity, ObjectReach, ObjectTable as TreeObjects, ObjectTableHandle,
};

use crate::WalletId;
use crate::routes::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoinRef {
    pub coin: CoinId,
    pub computer: ComputerId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SubWalletRef {
    pub coin: CoinId,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockchainHandle(pub Access);

impl Handle<ComputerId> for BlockchainHandle {
    const CLASS: ObjectClass = ObjectClass::Blockchain;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, self)
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>() == Some(self)
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        Some(ObjectReach::Computer(self.0.computer))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WalletHandle(pub WalletId);

impl Handle<ComputerId> for WalletHandle {
    const CLASS: ObjectClass = ObjectClass::Wallet;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, self)
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>() == Some(self)
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        None
    }
}

/// Coin identity excludes the computer used to open it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoinHandle(pub CoinRef);

impl Handle<ComputerId> for CoinHandle {
    const CLASS: ObjectClass = ObjectClass::Coin;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, &self.0.coin)
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| self.0.coin == other.0.coin)
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SubWalletHandle(pub SubWalletRef);

impl Handle<ComputerId> for SubWalletHandle {
    const CLASS: ObjectClass = ObjectClass::SubWallet;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, self)
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>() == Some(self)
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        None
    }
}

pub trait ObjectTableExt {
    fn blockchain(&self, id: ObjectId) -> Result<Access>;
    fn wallet(&self, id: ObjectId) -> Result<WalletId>;
    fn coin(&self, id: ObjectId) -> Result<CoinRef>;
    fn sub_wallet(&self, id: ObjectId) -> Result<SubWalletRef>;
    fn add_wallet(&mut self, wallet: WalletId) -> ObjectId;
    fn add_coin(&mut self, coin: CoinRef) -> ObjectId;
    fn add_sub_wallet(&mut self, sub_wallet: SubWalletRef) -> ObjectId;
}

impl ObjectTableExt for TreeObjects<ComputerId> {
    fn blockchain(&self, id: ObjectId) -> Result<Access> {
        Ok(self.get::<BlockchainHandle, WorldError>(id)?.0.clone())
    }

    fn wallet(&self, id: ObjectId) -> Result<WalletId> {
        Ok(self.get::<WalletHandle, WorldError>(id)?.0)
    }

    fn coin(&self, id: ObjectId) -> Result<CoinRef> {
        Ok(self.get::<CoinHandle, WorldError>(id)?.0)
    }

    fn sub_wallet(&self, id: ObjectId) -> Result<SubWalletRef> {
        Ok(self.get::<SubWalletHandle, WorldError>(id)?.0.clone())
    }

    fn add_wallet(&mut self, wallet: WalletId) -> ObjectId {
        self.insert(WalletHandle(wallet))
    }

    fn add_coin(&mut self, coin: CoinRef) -> ObjectId {
        self.insert(CoinHandle(coin))
    }

    fn add_sub_wallet(&mut self, sub_wallet: SubWalletRef) -> ObjectId {
        self.insert(SubWalletHandle(sub_wallet))
    }
}

impl ObjectTableExt for ObjectTableHandle<ComputerId> {
    fn blockchain(&self, id: ObjectId) -> Result<Access> {
        self.read(|objects| ObjectTableExt::blockchain(objects, id))
    }

    fn wallet(&self, id: ObjectId) -> Result<WalletId> {
        self.read(|objects| ObjectTableExt::wallet(objects, id))
    }

    fn coin(&self, id: ObjectId) -> Result<CoinRef> {
        self.read(|objects| ObjectTableExt::coin(objects, id))
    }

    fn sub_wallet(&self, id: ObjectId) -> Result<SubWalletRef> {
        self.read(|objects| ObjectTableExt::sub_wallet(objects, id))
    }

    fn add_wallet(&mut self, wallet: WalletId) -> ObjectId {
        self.write(|objects| ObjectTableExt::add_wallet(objects, wallet))
    }

    fn add_coin(&mut self, coin: CoinRef) -> ObjectId {
        self.write(|objects| ObjectTableExt::add_coin(objects, coin))
    }

    fn add_sub_wallet(&mut self, sub_wallet: SubWalletRef) -> ObjectId {
        self.write(|objects| ObjectTableExt::add_sub_wallet(objects, sub_wallet))
    }
}
