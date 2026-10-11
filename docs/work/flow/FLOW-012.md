# FLOW-012 — A goal the agent cannot finish loops

- Kind: speed
- Observed: the owner set the session goal "finish v3 batch". Its last step, the
  release, is the owner's by rule, so the stop hook sent the agent back eight times with
  nothing it was allowed to do.
- Proposal: nothing to build. A goal for a batch is worded to end at "ready to
  release"; the agent then stops on the release ping.
