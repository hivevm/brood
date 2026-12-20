# Glossary — Brood

> The **vocabulary** of this project: the terms everyone, humans and agents alike, uses in code,
> comments, documentation, and ADRs. It defines words and decides nothing. Whoever resolves a term
> adds it here in the same change ([NUC-documents-are-fixed §5](adr/NUC-documents-are-fixed.md)).

One term per concept, only terms specific to this domain. Say what a term *is* in one or two
sentences, and list under _Avoid:_ the synonyms it displaces, where there are any. A term the
specification, an ADR, or the code uses without an entry here is a gap to close, not a convention
to invent.

List each synonym under _Avoid:_ as one to three words, without prose around them. A synonym
inside a longer term of this glossary, such as "shape" in **Node shape**, is no synonym there.

- **Backend** — the part of Brood that talks to one kind of container platform: it lists
  containers, copies files into them, and runs commands in them. The first backend speaks the
  Docker API; a later one speaks Kubernetes.
  _Avoid:_ driver, provider.
- **Brood Server** — the static binary Brood places into a Workspace and starts there. It answers
  the client's calls for terminals, files, processes, and agents, and speaks only through the Exec
  Tunnel.
  _Avoid:_ agent binary.
- **Conversation** — an exchange with Claude Code that its transcript keeps and that can be taken up
  again.
  _Avoid:_ chat history, thread.
- **Definition** — the `devcontainer.json` of a source folder, and the files it names. Brood
  reads it itself and starts a Workspace from it.
  _Avoid:_ config, spec.
- **Exec Tunnel** — the byte stream between `brood` on the host and the Brood Server in a
  Workspace, made of the standard input and output of one exec in the container. The gRPC
  connection runs over it.
- **Foreign container** — a container of the engine that Brood did not start: it carries neither the
  label `brood.workspace` nor `brood.helper`. The UI shows it, and starts, stops, or removes it when
  the user confirms.
  _Avoid:_ external container, other Workspace.
- **Handshake** — the first call on a new Exec Tunnel. The client and the Brood Server exchange
  their protocol version in the `Hello` call, and the client goes on only when they match.
  _Avoid:_ negotiation.
- **Login** — what lets Claude Code or `gh` act for an account: a file, the folder that holds it, or
  a token in a variable.
- **Profile** — a named pair of login folders on the host, one for Claude Code and one for `gh`,
  that a Workspace gets in place of the host's own.
- **Session** — a terminal or a process that the Brood Server runs in a Workspace on a client's
  behalf. It outlives the client: one client at a time attaches to it and detaches from it.
  _Avoid:_ job.
- **Ticket Workspace** — a Workspace that holds the checkout of one ticket of a NUC project, at
  `/workspaces/<repo>--<ticket>` on the ticket's branch.
- **Trusted source** — a Git repository, or all of an owner's, that the user listed so that its new
  Workspaces get the logins the user chose for it.
- **Workspace** — one Dev Container that Brood started, with its source, a local folder or a Git
  URL, and its name. Each Workspace has a path of its own, `/workspaces/<name>`.
  _Avoid:_ instance, box.
