//! One POST per new content hash. Never POST a pending or uncertain hash.
//! Save operation IDs before polling so a later invocation can resume by GET.

use serde_json::{Value, json};

use super::super::http::{Api, Failure};
use super::super::local::{self, Snapshot};
use super::super::{Receipt as Reply, creator};
use super::catalog::{Catalog, Group, Kind, MAX_BYTES};
use super::state::{Receipt, Store};
use crate::{Result, sha256};

fn record(store: &mut Store, group: &Group, receipt: Option<Receipt>) -> Result<()> {
	store.record(&group.file.sha256, group.kind, receipt)
}

fn post(api: &Api, store: &mut Store, owner: &str, group: &Group, report: &mut Value) -> Result<Reply> {
	let file = &group.file;
	let data = local::read(&file.path, MAX_BYTES)?;
	if sha256(&data)? != file.sha256 {
		return Err("El recurso cambió después de la revisión. Revisa de nuevo el plan.".into());
	}
	let snapshot = Snapshot::write(&data, file)?;
	let metadata = json!({
		"assetType":group.kind, "displayName":group.display_name,
		"description":"", "creationContext":{"creator":creator(owner)?}
	});
	// If the process exits anywhere between here and a confirmed response,
	// recovery requires checking Creator Dashboard, never a speculative retry.
	record(store, group, Some(Receipt::Uncertain))?;
	report["uploadAttempted"] = json!(true);
	let response = Reply::decode(api.create(&metadata, &snapshot), None);
	if let Some(id) = &response.operation {
		record(store, group, Some(Receipt::Pending { operation: id.clone() }))?;
	}
	Ok(response)
}

fn accepted(kind: Kind, returned: Option<&str>) -> bool {
	match kind {
		Kind::Image => returned.is_none_or(|k| k == "Image"),
		Kind::Audio => returned.is_none_or(|k| k == "Audio"),
		Kind::Model => returned.is_none_or(|k| k == "Model"),
	}
}

fn settle(store: &mut Store, owner: &str, group: &Group, reply: Reply, sent: bool, result: &mut Value) -> Result<bool> {
	result["operation"] = json!(reply.operation);
	match reply.outcome {
		Ok(None) => {
			result["state"] = json!("pending");
			Ok(true)
		}
		Ok(Some(asset))
			if accepted(group.kind, asset.kind.as_deref()) && asset.owner.as_ref().is_none_or(|s| s == owner) =>
		{
			result["state"] = json!("ready");
			result["assetId"] = json!(asset.id);
			record(store, group, Some(Receipt::Ready { id: asset.id }))?;
			Ok(true)
		}
		other => {
			let failure = other.err().unwrap_or(Failure::Mismatch);
			if matches!(failure, Failure::OperationFailed)
				|| (sent
					&& reply.operation.is_none()
					&& matches!(
						failure,
						Failure::Unavailable
							| Failure::Http {
								status: 400 | 401 | 403 | 404 | 413 | 415 | 422 | 429
							}
					)) {
				// A definite rejection is eligible for a future, explicitly approved plan.
				record(store, group, None)?;
				result["state"] = json!("rejected");
			} else {
				result["state"] = json!("unconfirmed");
			}
			result["failure"] = json!(failure);
			result["error"] = json!(failure.hint());
			Ok(false)
		}
	}
}

pub(super) fn run(owner: &str, catalog: &Catalog, store: &mut Store, report: &mut Value, wait: u64) -> Result<()> {
	let api = Api::load()?;
	let mut pending = 0;
	for (key, group) in &catalog.groups {
		let (reply, sent) = match store.get(key).map(|item| &item.receipt) {
			Some(Receipt::Ready { .. }) => continue,
			Some(Receipt::Uncertain) => return Err("Hay un recurso sin confirmar. Revisa el inventario.".into()),
			Some(Receipt::Pending { operation }) => (Reply::query(&api, operation, 30), false),
			None => (post(&api, store, owner, group, report)?, true),
		};
		let mut result = json!({"sha256": key, "requested":if sent {"create"} else {"query"}});
		let success = settle(store, owner, group, reply.wait(&api, wait), sent, &mut result)?;
		if result["state"] == "pending" {
			pending += 1;
		}
		if !success {
			report["ok"] = json!(false);
			report["state"] = result["state"].clone();
			report["error"] = result["error"].clone();
		}
		report["results"]
			.as_array_mut()
			.ok_or("Falta el informe de resultados.")?
			.push(result);
		if !success {
			return Ok(());
		}
	}
	if pending > 0 {
		report["state"] = json!("pending");
	}
	Ok(())
}
