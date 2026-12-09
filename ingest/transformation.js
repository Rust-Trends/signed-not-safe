// Svix Ingest transformation: forward ids and typed facts, drop the prose.
// Attach it to the destination endpoint of a GitHub source
// (endpoint > Advanced > Transformations). Svix calls `handler` for every delivery.
function handler(webhook) {
  const p = webhook.payload;
  if (p.action !== "opened") { webhook.cancel = true; return webhook; }
  webhook.payload = {
    action: p.action,
    issue: { number: p.issue.number, author_association: p.issue.author_association },
    repository: { full_name: p.repository.full_name },
  };
  return webhook;
}
