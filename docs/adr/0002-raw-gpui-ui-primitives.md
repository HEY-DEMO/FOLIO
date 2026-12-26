# Raw GPUI with Internal UI Primitives

We decided to build the UI layer directly on `gpui` with a thin internal `ui` primitives module rather than adopting a third-party GPUI widget library (such as `gpui-component`) upfront.

External GPUI widget crates often pin specific upstream `gpui` revisions and impose their own styling and state conventions; a small local `ui` layer avoids dependency lock-in while keeping UI chrome isolated and replaceable later.
