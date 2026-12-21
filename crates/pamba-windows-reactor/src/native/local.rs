use super::bindings::*;
use std::{
    any::*, cell::*, collections::*, marker::PhantomData, rc::*, sync::atomic::*, thread::*,
};
use windows_core::{Result, *};

thread_local! {
    static VALUES: RefCell<HashMap<u64, Rc<dyn Any>>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const RPC_E_WRONG_THREAD: HRESULT = HRESULT(0x8001010Eu32 as i32);
const RO_E_CLOSED: HRESULT = HRESULT(0x80000013u32 as i32);

fn register<T: 'static>(value: T) -> u64 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    VALUES.with(|values| assert!(values.borrow_mut().insert(id, Rc::new(value)).is_none()));
    id
}

fn remove(id: u64) {
    let value = VALUES.with(|values| values.borrow_mut().remove(&id));
    drop(value);
}

fn with_value<T: 'static>(id: u64, owner: ThreadId, callback: impl FnOnce(&T)) {
    assert_eq!(current().id(), owner, "callback invoked off its UI thread");
    let value = VALUES.with(|values| values.borrow().get(&id).cloned());
    // App shutdown cancels registrations even if native code still holds the delegate.
    if let Some(value) = value {
        callback(value.downcast_ref::<T>().unwrap());
    }
}

fn try_with_value<T: 'static, R>(
    id: u64,
    owner: ThreadId,
    callback: impl FnOnce(&T) -> R,
) -> Result<R> {
    if current().id() != owner {
        return Err(Error::from_hresult(RPC_E_WRONG_THREAD));
    }
    let value = VALUES.with(|values| values.borrow().get(&id).cloned());
    let value = value.ok_or_else(|| Error::from_hresult(RO_E_CLOSED))?;
    Ok(callback(value.downcast_ref::<T>().unwrap()))
}

pub(super) fn clear() {
    let values = VALUES.with(|values| std::mem::take(&mut *values.borrow_mut()));
    drop(values);
}

pub(super) struct Local<T> {
    id: u64,
    owner: ThreadId,
    dispatcher: DispatcherQueue,
    marker: PhantomData<fn() -> T>,
}

impl<T: 'static> Local<T> {
    pub(super) fn new(value: T) -> Self {
        let dispatcher = DispatcherQueue::GetForCurrentThread().unwrap();
        Self {
            id: register(value),
            owner: current().id(),
            dispatcher,
            marker: PhantomData,
        }
    }

    fn with(&self, callback: impl FnOnce(&T)) {
        with_value(self.id, self.owner, callback);
    }

    pub(super) fn try_with<R>(&self, callback: impl FnOnce(&T) -> R) -> Result<R> {
        try_with_value(self.id, self.owner, callback)
    }
}

impl<T> Drop for Local<T> {
    fn drop(&mut self) {
        if current().id() == self.owner {
            remove(self.id);
        } else {
            let id = self.id;
            let handler = DispatcherQueueHandler::new(move || remove(id));
            // Rejected cleanup is covered by the UI thread's shutdown clear.
            _ = self
                .dispatcher
                .TryEnqueueWithPriority(DispatcherQueuePriority::Normal, &handler)
                .unwrap();
        }
    }
}

pub(super) fn task(callback: impl Fn() + 'static) -> impl Fn() + Send + Sync {
    let callback = Local::new(callback);
    move || callback.with(|callback| callback())
}

pub(super) fn handler<A, B, F>(callback: F) -> impl Fn(InRef<'_, A>, InRef<'_, B>) + Send + Sync
where
    A: RuntimeType + 'static,
    B: RuntimeType + 'static,
    F: Fn(InRef<'_, A>, InRef<'_, B>) + 'static,
{
    let callback = Local::new(callback);
    move |sender, args| callback.with(|callback| callback(sender, args))
}
