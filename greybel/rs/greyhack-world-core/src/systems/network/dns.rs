//! Grey Hack `IpGenerator.UniqueNameToIP`.

use std::rc::Rc;

use greyhack_behaviour::{WEB_PREFIX, decode_unique_name};
use greyhack_world_modules::Dep;

use crate::storage::RouterRepository;
use crate::systems::{Dns as DnsService, RouterService};
use crate::{Contact, Result, WorldRef};

impl DnsService {
    /// Prepends `www.`; registered address first, then domain-encoded (`IpGenerator.UniqueNameToIP`).
    pub async fn resolve_domain(&self, domain: &str) -> Result<Option<String>> {
        let address = if domain.starts_with(WEB_PREFIX) {
            domain.to_owned()
        } else {
            format!("{WEB_PREFIX}{domain}")
        };

        // Grey Hack `ServerMap.RouterNode.GetDomain`.
        Ok(self
            .routers
            .resolve_domain(&address[WEB_PREFIX.len()..])
            .await?
            .or_else(|| decode_unique_name(&self.world.world_seed(), &address)))
    }

    pub async fn query_whois(&self, public_ip: &str) -> Result<Option<(String, Option<Contact>)>> {
        let router = match self
            .network_generation
            .find_or_generate_router(&self.world, public_ip)
            .await?
        {
            Some(router) => self.router_rows.find_router(router).await?,
            None => None,
        };

        // Grey Hack `ServerMap.RouterNode.GetWebAddress`.
        Ok(router.map(|router| {
            let address = if router.domain.is_empty() {
                router.domain
            } else {
                format!("{WEB_PREFIX}{}", router.domain)
            };

            (address, router.contact)
        }))
    }
}

pub struct Dns {
    pub(crate) world: WorldRef,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub network_generation: Dep<dyn crate::NetworkGeneration>,
    pub(crate) routers: Dep<RouterService>,
}

impl Dns {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            network_generation: registry.request(),
            router_rows,
            routers: registry.request(),
        }
    }
}
