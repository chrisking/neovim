# Mutation smoke test: `event/multiqueue`

Base `4662f47c14`, seed 1, 14 mutants in tested functions: **9 killed, 5 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `multiqueue_oneshot_event` | src/nvim/event/multiqueue.c:288 [eq] `if ((--data->refcount) == 0) {` -> `if ((--data->refcount) != 0) {` |
| 2 | killed-by-unittest | `multiqueueitem_get_event` | src/nvim/event/multiqueue.c:214 [delete] `QUEUE_REMOVE(&item->data.item.parent_item->node);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-functionaltest | `multiqueue_free` | src/nvim/event/multiqueue.c:112 [delete] `assert(self);` -> `;  // [mutant: statement deleted]` |
| 4 | survived | `multiqueue_remove` | src/nvim/event/multiqueue.c:231 [delete] `assert(!item->link \|\| !self->parent);  // Only a parent queue has link-nodes` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-unittest | `multiqueueitem_get_event` | src/nvim/event/multiqueue.c:207 [delete] `QUEUE_REMOVE(&child->node);` -> `;  // [mutant: statement deleted]` |
| 6 | survived | `multiqueue_remove` | src/nvim/event/multiqueue.c:227 [delete] `assert(self->size > 0);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `multiqueueitem_get_event` | src/nvim/event/multiqueue.c:216 [delete] `xfree(item->data.item.parent_item);` -> `;  // [mutant: statement deleted]` |
| 8 | survived | `multiqueueitem_get_event` | src/nvim/event/multiqueue.c:201 [delete] `assert(!multiqueue_empty(linked));` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `multiqueue_move_events` | src/nvim/event/multiqueue.c:149 [delete] `multiqueue_put_event(dest, event);` -> `;  // [mutant: statement deleted]` |
| 10 | survived | `multiqueue_free` | src/nvim/event/multiqueue.c:121 [delete] `QUEUE_REMOVE(q);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-unittest (timeout) | `multiqueue_put_event` | src/nvim/event/multiqueue.c:137 [delete] `multiqueue_push(self, event);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-unittest (timeout) | `multiqueue_push` | src/nvim/event/multiqueue.c:244 [delete] `QUEUE_INSERT_TAIL(&self->headtail, &item->node);` -> `;  // [mutant: statement deleted]` |
| 13 | survived | `multiqueue_oneshot_event` | src/nvim/event/multiqueue.c:289 [delete] `xfree(data);` -> `;  // [mutant: statement deleted]` |
| 14 | killed-by-unittest | `multiqueue_remove` | src/nvim/event/multiqueue.c:231 [logic] `assert(!item->link \|\| !self->parent);  // Only a parent queue has link-nodes` -> `assert(!item->link && !self->parent);  // Only a parent queue has link-nodes` |
