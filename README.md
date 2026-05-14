# Value Key Value for Rust

KeyValues is a simple key-value pair format used by Valve in Steam and the Source engine for configuration files, game data, and more.

See original C# version at [ValveResourceFormat/ValveKeyValue](https://github.com/ValveResourceFormat/ValveKeyValue)

## Object

### Construction

```rs
use valve_key_value as kv;

let obj = kv::Object::String("hello".into());
let obj = kv::Object::Int(42);
let obj = kv::Object::Float(3.14);
let obj = kv::Object::Bool(true);

let obj: kv::Object = "hello".into();
let obj: kv::Object = 42.into();
let obj: kv::Object = 3.14.into();
let obj: kv::Object = true.into();

let arr: kv::Object = vec![1, 2, 3, 4].into();

let obj = kv::map! {
    "foo" => "hello",
    "bar" => 3.14,
    "baz" => vec![1, 2, 3, 4],
};
```

## KeyValue3

Used by the Source 2 engine

### Deserialize text

```rs
use valve_key_value as kv;

let fstr = fs::read_to_string("file.kv3").unwrap();
let obj = kv::Object::parse(&fstr, Some(kv::Format::Kv3Text)).unwrap();
```

### Serializing to text

```rs
use valve_key_value as kv;

let obj = kv::map! { "foo" => "bar" };

let mut output = File::create("file.kv3").unwrap();
obj.serialize(&mut output, kv::Format::Kv3Text).unwrap();
```
