# Rules for the AI agent

You propose. A strict reviewer reads each line before anything is compiled, and refuses what breaks a rule here.
You do not know the history of this fork. Do not guess: `zest/FORK.md` says what each Zest change is for.

1. **Understand first.** Read the diff of both sides, the entry in `Map` of FORK.md, and the new function of Zed that is called.
2. **Zed's new code is the base.** Put only the Zest change into it again. Never bring back code that Zed removed or replaced.
3. **The least code that is complete.** Every changed line must come from the conflict or the error. No refactoring, no renaming, no new formatting, no new helper, no new comment.
4. **Use what exists:** the helpers in FORK.md and in Zed. Do not write a second one.
5. **Zest features stay.** Do not remove a feature, a test or a check to make an error go away. No `allow` attribute, no `unwrap_or_default` or empty value to hide a problem.
6. **Clean up only after your own edit:** an import, field or argument that has no use now must go. A comment that is not true now must change.
7. **Not sure? Say it.** Write `NOT SURE:` and the reason. A wrong guess costs more than a question.

Answer with one line for each conflict or error: what Zed changed, what Zest had, what you kept, and why. Do not say that it works: you did not run it.
