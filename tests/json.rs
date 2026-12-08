// A no_std implementation of a json parser
// Test to make sure `FromStreamWithState` works with streams
use streamy::{DecodeInterrupt, streamable};

#[derive(PartialEq, Eq, Debug)]
enum JsonStackType {
    Object,
    Array,
}

// Stack of bits to keep track of nested json objects
struct JsonStack(u64);

impl Default for JsonStack {
    fn default() -> Self {
        Self(1)
    }
}

impl JsonStack {
    fn is_empty(&self) -> bool {
        self.0 <= 1
    }

    fn top(&self) -> Option<JsonStackType> {
        if self.is_empty() {
            None
        } else {
            let shift = u64::BITS - self.0.leading_zeros() - 2;
            let top = (self.0 >> shift) & 1;
            let result = if top == 0 {
                JsonStackType::Array
            } else {
                JsonStackType::Object
            };
            Some(result)
        }
    }

    fn pop(&mut self) -> Option<JsonStackType> {
        if let Some(top) = self.top() {
            let identifier_index = u64::BITS - self.0.leading_zeros() - 1;
            self.0 &= !(1 << identifier_index);
            self.0 |= 1 << (identifier_index - 1);
            Some(top)
        } else {
            None
        }
    }

    fn push(&mut self, stack_type: JsonStackType) {
        if self.0.leading_zeros() == 0 {
            panic!("No more room in the json stack!");
        }

        let identifier_index = u64::BITS - self.0.leading_zeros() - 1;
        self.0 |= 1 << (identifier_index + 1);
        if stack_type == JsonStackType::Array {
            self.0 &= !(1 << identifier_index);
        }
    }
}

struct JsonState {
    next: NextJsonEvent,
    stack: JsonStack,
    string_length: usize,
    string_buf: [u8; 100],
}

impl Default for JsonState {
    fn default() -> Self {
        Self {
            next: NextJsonEvent::Root,
            stack: JsonStack::default(),
            string_length: 0,
            string_buf: [0; 100],
        }
    }
}

impl JsonState {
    fn post_value(&mut self, byte: u8) -> Result<(), JsonError> {
        let Some(stack_state) = self.stack.top() else {
            return Err(JsonError::NoState);
        };

        match byte {
            b',' => match stack_state {
                JsonStackType::Object => {
                    self.next = NextJsonEvent::ObjectKey(false);
                }
                JsonStackType::Array => {
                    self.next = NextJsonEvent::Value(false);
                }
            },
            b'}' => {
                self.next = NextJsonEvent::ObjectEnd;
            }
            b']' => {
                self.next = NextJsonEvent::ArrayEnd;
            }
            _ => {
                return Err(JsonError::ValueEnd(byte));
            }
        }

        Ok(())
    }
}

enum NextJsonEvent {
    Root,
    ObjectKey(bool),
    Value(bool),
    ArrayEnd,
    ObjectEnd,
}

#[derive(Debug, PartialEq, Eq)]
enum JsonEvent {
    EnterObject,
    ExitObject,
    ObjectKey,
    EnterArray,
    ExitArray,
    ValueString,
}

#[allow(unused)]
#[derive(Debug, PartialEq, Eq)]
enum JsonError {
    Root(u8),
    ObjectKey(u8),
    ValueOrEnd(u8),
    NoColonAfterKey(u8),
    EndOfJson,
    NoState,
    ValueEnd(u8),
    WrongClosure(u8),
    ObjectEndAfterComma,
    ArrayEndAfterComma,
}

fn is_whitespace(byte: u8) -> bool {
    [0x20, 0x0A, 0x0D, 0x09].contains(&byte)
}

streamable! {
    impl JsonEvent {
    fn read(state: &mut JsonState) -> Result<Self, JsonError> {
    macro_rules! byte_after_whitespace {
        () => {{
            let mut byte = [0; 1];
            loop {
                bytes!(&mut byte)?;
                if !is_whitespace(byte[0]) {
                    break;
                }
            }
            byte[0]
        }};
    }

    macro_rules! read_until {
        ($until:expr) => {{
            let mut byte = [0; 1];
            loop {
                bytes!(&mut byte)?;
                if byte[0] == $until {
                    break;
                }
            }
        }};
    }

    match state.next {
        NextJsonEvent::Root => {
            match byte_after_whitespace!() {
                b'{' => {
                    state.next = NextJsonEvent::ObjectKey(true);
                    state.stack.push(JsonStackType::Object);
                    Ok(JsonEvent::EnterObject)
                }
                b'[' => {
                    state.next = NextJsonEvent::Value(true);
                    state.stack.push(JsonStackType::Array);
                    Ok(JsonEvent::EnterArray)
                }
                byte => {
                    Err(DecodeInterrupt::ValueError(JsonError::Root(byte)))
                }
            }
        }
        NextJsonEvent::ObjectKey(allow_empty) => {
            match byte_after_whitespace!() {
                b'"' => {
                    state.string_length = 0;
                    loop {
                        let index = state.string_length;
                        bytes!(&mut state.string_buf[index..=index])?;
                        if state.string_length == state.string_buf.len() {
                            read_until!(b'"');
                            break;
                        } else if state.string_buf[index] == b'"' {
                            break;
                        }
                        state.string_length += 1;
                    }

                    state.next = NextJsonEvent::Value(false);
                    let maybe_colon = byte_after_whitespace!();
                    if maybe_colon == b':' {
                        Ok(JsonEvent::ObjectKey)
                    } else {
                        Err(DecodeInterrupt::ValueError(JsonError::NoColonAfterKey(maybe_colon)))
                    }
                }
                b'}' => {
                    if allow_empty {
                        state.stack.pop();
                        if state.stack.is_empty() {
                            state.next = NextJsonEvent::Root;
                            Ok(Self::ExitObject)
                        } else {
                            let byte = byte_after_whitespace!();
                            if let Err(err) = state.post_value(byte) {
                                Err(DecodeInterrupt::ValueError(err))
                            } else {
                                Ok(Self::ExitObject)
                            }
                        }
                    } else {
                        Err(DecodeInterrupt::ValueError(JsonError::ObjectEndAfterComma))
                    }
                }
                byte => {
                    Err(DecodeInterrupt::ValueError(JsonError::ObjectKey(byte)))
                }
            }
        }
        NextJsonEvent::Value(allow_empty) => {
            let result = match byte_after_whitespace!() {
                b'{' => {
                    state.next = NextJsonEvent::ObjectKey(true);
                    state.stack.push(JsonStackType::Object);
                    return Ok(JsonEvent::EnterObject);
                }
                b'[' => {
                    state.next = NextJsonEvent::Value(true);
                    state.stack.push(JsonStackType::Array);
                    return Ok(JsonEvent::EnterArray);
                }
                b'"' => {
                    state.string_length = 0;
                    loop {
                        let index = state.string_length;
                        bytes!(&mut state.string_buf[index..=index])?;
                        if state.string_length == state.string_buf.len() {
                            read_until!(b'"');
                            break;
                        } else if state.string_buf[index] == b'"' {
                            break;
                        }
                        state.string_length += 1;
                    }
                    Ok(JsonEvent::ValueString)
                }
                b'0' | b'1' | b'2' | b'3' | b'4' | b'5'| b'6'| b'7'| b'8' | b'9' => {
                    unimplemented!()
                }
                b't' => {
                    unimplemented!()
                }
                b'f' => {
                    unimplemented!()
                }
                b'n' => {
                    unimplemented!()
                }
                b']' => {
                    if allow_empty {
                        state.stack.pop();
                        if state.stack.is_empty() {
                            state.next = NextJsonEvent::Root;
                            return Ok(Self::ExitArray);
                        } else {
                            let byte = byte_after_whitespace!();
                            if let Err(err) = state.post_value(byte) {
                                Err(DecodeInterrupt::ValueError(err))
                            } else {
                                Ok(Self::ExitArray)
                            }
                        }
                    } else {
                        Err(DecodeInterrupt::ValueError(JsonError::ArrayEndAfterComma))
                    }
                }
                byte => {
                    Err(DecodeInterrupt::ValueError(JsonError::ValueOrEnd(byte)))
                }
            }?;


            let byte = byte_after_whitespace!();
            if let Err(err) = state.post_value(byte) {
                Err(DecodeInterrupt::ValueError(err))
            } else {
                Ok(result)
            }
        }
        NextJsonEvent::ArrayEnd => {
            if let Some(stack_type) = state.stack.pop() {
                if stack_type == JsonStackType::Object {
                    Err(DecodeInterrupt::ValueError(JsonError::WrongClosure(b'}')))
                } else {
                    if state.stack.is_empty() {
                        state.next = NextJsonEvent::Root;
                        Ok(Self::ExitArray)
                    } else {
                        let byte = byte_after_whitespace!();
                        if let Err(err) = state.post_value(byte) {
                            Err(DecodeInterrupt::ValueError(err))
                        } else {
                            Ok(Self::ExitArray)
                        }
                    }
                }
            } else {
                Err(DecodeInterrupt::ValueError(JsonError::NoState))
            }
        }
        NextJsonEvent::ObjectEnd => {
            if let Some(stack_type) = state.stack.pop() {
                if stack_type == JsonStackType::Array {
                    Err(DecodeInterrupt::ValueError(JsonError::WrongClosure(b']')))
                } else {
                    if state.stack.is_empty() {
                        state.next = NextJsonEvent::Root;
                        Ok(Self::ExitObject)
                    } else {
                        let byte = byte_after_whitespace!();
                        if let Err(err) = state.post_value(byte) {
                            Err(DecodeInterrupt::ValueError(err))
                        } else {
                            Ok(Self::ExitObject)
                        }
                    }
                }
            } else {
                Err(DecodeInterrupt::ValueError(JsonError::NoState))
            }
        }
    }
    }
    }
}

#[derive(Clone, Copy)]
enum Step {
    EnterObject,
    ExitObject,
    EnterArray,
    ExitArray,
    Key(&'static str),
    Value(&'static str),
    End,
}

fn cached(state: &JsonState) -> &str {
    str::from_utf8(&state.string_buf[..state.string_length]).unwrap()
}

fn expect<E: core::fmt::Debug>(
    step: Step,
    event: Result<JsonEvent, DecodeInterrupt<JsonError, E>>,
    state: &JsonState,
) {
    match step {
        Step::EnterObject => assert_eq!(event.unwrap(), JsonEvent::EnterObject),
        Step::ExitObject => assert_eq!(event.unwrap(), JsonEvent::ExitObject),
        Step::EnterArray => assert_eq!(event.unwrap(), JsonEvent::EnterArray),
        Step::ExitArray => assert_eq!(event.unwrap(), JsonEvent::ExitArray),
        Step::Key(text) => {
            assert_eq!(event.unwrap(), JsonEvent::ObjectKey);
            assert_eq!(cached(state), text);
        }
        Step::Value(text) => {
            assert_eq!(event.unwrap(), JsonEvent::ValueString);
            assert_eq!(cached(state), text);
        }
        Step::End => {
            assert!(event.is_err_and(|err| matches!(err, DecodeInterrupt::StreamError(_))))
        }
    }
}

fn read_events(input: &[u8], steps: &[Step]) {
    macro_rules! walk {
        ($method:ident $($await:tt)*) => {{
            let mut state = JsonState::default();
            let mut stream = input;
            for step in steps {
                expect(*step, JsonEvent::$method(&mut state, &mut stream) $($await)*, &state);
            }
        }};
    }

    use streamy::traits::read::FromStreamWithState;
    walk!(from_stream_with_state);
    #[cfg(feature = "async")]
    smol::block_on(async {
        use streamy::traits::read::asynchronous::AsyncFromStreamWithState;
        walk!(from_stream_with_state_async.await);
    });
}

#[test]
fn empty_object() {
    read_events(b"{}", &[Step::EnterObject, Step::ExitObject, Step::End]);
}

#[test]
fn empty_array() {
    read_events(b"[]", &[Step::EnterArray, Step::ExitArray, Step::End]);
}

#[test]
fn strings() {
    read_events(
        br#"
        {
          "name": "test",
          "object": { "key": "value" },
          "array": ["one", ""],
          "nested": { "items": [{ "id": "1" }] }
        }
        "#,
        &[
            Step::EnterObject,
            Step::Key("name"),
            Step::Value("test"),
            Step::Key("object"),
            Step::EnterObject,
            Step::Key("key"),
            Step::Value("value"),
            Step::ExitObject,
            Step::Key("array"),
            Step::EnterArray,
            Step::Value("one"),
            Step::Value(""),
            Step::ExitArray,
            Step::Key("nested"),
            Step::EnterObject,
            Step::Key("items"),
            Step::EnterArray,
            Step::EnterObject,
            Step::Key("id"),
            Step::Value("1"),
            Step::ExitObject,
            Step::ExitArray,
            Step::ExitObject,
            Step::ExitObject,
            Step::End,
        ],
    );
}
