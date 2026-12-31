# Syntax features

Outside strict mode, Greybel accepts the syntax in this chapter in addition to GreyScript. A build writes each feature as plain GreyScript, so the built program runs in Grey Hack; the formatter preserves the source as written. Strict mode rejects all of them.

Each feature can be turned off in `greybel.json`. A feature that isn't listed stays on:

```json
{
  "syntax": {
    "ternary": false,
    "classes": false
  }
}
```

The names are `number-literals`, `templates`, `declarations`, `enum`, `spread`, `map-shorthand`, `assert`, `short-functions`, `destructuring-assignments`, `for-index`, `switch`, `export`, `ternary`, `coalesce`, `optional-chains`, `classes` and `types`. Builds, runs, the language server and the editor use the setting.

## Number literals

Numbers can be written in hexadecimal (`0x`), octal (`0o`) and binary (`0b`), and `_` can separate digits. A build writes them as decimal numbers.

```
print 0xFF      // 255
print 0o17      // 15
print 0b1010    // 10
print 1_000_000 // 1000000
```

## String templates

A string starting with `#"` is a template: each `{...}` contains an expression whose value is inserted. `{{` and `}}` write braces, and `""` writes a quote. A build writes the template as string concatenation, so the result is always a string.

```
name = "Ada"
items = [1, 2, 3]
print #"Hello {name}, {items.len} items" // Hello Ada, 3 items
print #"{{literal}} and ""quotes"""      // {literal} and "quotes"
```

## let and const

`let` and `const` can start an assignment to a name. A build writes the plain assignment. The type analyzer reports assignments to a `const` and a second `let` of the same name in one function. With the `missing-let` diagnostic switched on, it also reports assignments that create a variable without `let` or `const`.

```
let count = 0
const LIMIT = 3
count += LIMIT
print count // 3
```

Variables are still scoped to the function, as in GreyScript; `let` doesn't create a block scope. `let` and `const` remain valid names, as in `let = 1`.

## Enums

`enum Name` lists one entry per line up to `end enum`. An entry without a value gets the previous number plus 1, starting at 0; values are number or string literals, and an entry after a string value needs its own value. A build writes the enum as a map.

```
enum Color
    Red
    Green
    Blue = 10
    Custom = "custom"
end enum
print Color.Green  // 1
print Color.Blue   // 10
print Color.Custom // custom
```

With `const enum`, a build also writes the value in place of every `Name.Entry` read in the files of the build. A file that uses the enum's name as a variable or parameter retains its reads. The map is still written, so `Name[key]` still works.

## Spread and map shorthand

`...` inserts the items of a list or the entries of a map into a literal; for maps, a later entry replaces an earlier one with the same key. `{name, port}` is short for `{"name": name, "port": port}`.

```
defaults = {"port": 22, "verbose": 0}
options = {...defaults, "verbose": 1}
print options.port    // 22
print options.verbose // 1
numbers = [...[1, 2], 3]
print numbers.len     // 3
name = "web"
port = 80
service = {name, port}
print service.name    // web
```

A key written as a plain name in GreyScript, such as `{name: 1}`, retains its meaning: the key is the value of `name`. Shorthand only applies to an entry without `:`.

## Destructuring

A list pattern `[a, b] = value` assigns the items of a list by position, and `...name` takes the remaining items. A map pattern `{key} = value` assigns the entries with those keys; `key as name` assigns to another name and `key = default` gives a default when the entry is missing or `null`. Patterns can be nested and can follow `let` or `const`.

```
[user, host] = "root@10.0.0.1".split("@")
print user       // root
print host       // 10.0.0.1
[first, ...others] = [1, 2, 3]
print others.len // 2
config = {"name": "web", "port": 80}
{name, port as p, timeout = 30} = config
print p          // 80
print timeout    // 30
[a, b] = [1, 2]
[a, b] = [b, a]
print a          // 2
```

A build writes one assignment per name, through a temporary when the right side isn't a variable.

## Loop index and patterns

`for i, item in items` also assigns the item's index to `i`. A pattern after `for` destructures each item: `for [x, y] in points` and `for {key, value} in map`. Both can be combined, as in `for i, [x, y] in points`.

```
for i, name in ["a", "b"]
    print i + ":" + name // 0:a, then 1:b
end for
for [x, y] in [[1, 2], [3, 4]]
    print x + y          // 3, then 7
end for
for {key, value} in {"a": 1}
    print key + value    // a1
end for
```

With two names, the first one is always the index, for maps too; use `{key, value}` for a map's keys and values.

## Short functions

`(x) => x * 2` is a function returning the expression after `=>`. With `=>` at the end of a line, the body continues on the following lines up to `end function`. Parameters can have defaults and types, as in `function`.

```
double = (x) => x * 2
print double(4)               // 8
apply = function(f, value)
    return f(value)
end function
print apply((x) => x + 1, 2)  // 3
describe = (count) =>
    if count == 1 then return "one item"
    return count + " items"
end function
print describe(3)             // 3 items
```

In call arguments only the one-line form is accepted. A build writes it as the function form GreyScript accepts there, `items.map(function(x))` with the body on the following lines.

## switch

`switch subject` compares the subject with each `case`, which can list several values, and runs the first matching case; `case is Type` checks the subject with `isa`, and `else` runs when no case matches. The statement ends with `end switch`. There is no fall-through, and `break` retains its meaning for an enclosing loop.

```
describe = function(value)
    switch value
        case 0, 1
            return "small"
        case is string
            return "text"
        else
            return "other"
    end switch
end function
print describe(1)    // small
print describe("x")  // text
print describe([])   // other
```

A build writes an `if`/`else if` chain.

## Ternary, ?? and optional chains

`condition ? a : b` is `a` when the condition is true and `b` otherwise; only one of the two is evaluated. `a ?? b` is `a` unless `a` is `null`, and `b` is only evaluated in that case. An optional chain `a?.b`, `a?.[i]` or `f?.(x)` is `null` for the entire chain when the value before `?.` is `null`.

```
enabled = 1
print enabled ? "on" : "off"      // on
port = null
print port ?? 22                  // 22
user = {"profile": {"name": "Ada"}}
print user?.profile?.name         // Ada
nobody = null
print nobody?.profile.name ?? "-" // -
callback = null
print callback?.(1) == null       // 1
```

A `?.` only checks for `null`: reading a key that doesn't exist still raises `Key Not Found`. A build computes these values in temporaries before the statement that uses them, preserving the order in which the statement evaluates its parts. On the right side of `and`/`or`, in a parameter default and in an `assert` message they are a build error, because there the value is only evaluated sometimes.

## assert

`assert condition` exits the program when the condition is false, with "Assertion failed at" and the file and line; `assert condition, message` exits with the message.

```
port = 22
assert port > 0, "port must be positive"
print "checked" // checked
```

Setting the build variable `NO_ASSERTS`, for example with `--env-vars NO_ASSERTS=1`, removes all asserts from builds and runs.

## Modules: export and named imports

`export name = value` at the top level of a module assigns the value and adds it to `module.exports`; `export class Name` does the same for a class, as described in Classes below. `#import {a, b as c} from "path"` imports single exports by name; the module still runs once, and each name is a copy of the export at the time of the import. See [Greybel](#guide-greybel) for `#import`.

`module` exists only while running a file loaded with `#import` or one of its includes. An entry file and the files it includes or loads with `import_code` or `#include_once` run in the main program, where `export` would stop the program with `Undefined Identifier`. The type analyzer reports such an `export` as an error (`export-outside-module`), and builds and runs refuse the program. This applies to a file that is both an entry and imported by another file: put the exports into a module that both files import.

The module `lib/format.src`:

```
export pad = function(text, size)
    while text.len < size
        text = " " + text
    end while
    return text
end function
export VERSION = 2
```

A program using it:

```
#import {pad, VERSION as version} from "lib/format.src"
print "[" + pad("7", 3) + "]" // [  7]
print version     // 2
```

## Classes

`class Name` up to `end class` declares a class with fields and methods. A method is written as `name(parameters)` up to `end function`; the method named `constructor` sets up a new instance and returns `self`. `Name.create(arguments)` makes an instance and calls its constructor with the arguments.

```
class Animal
    sound = "..."

    constructor(name)
        self.name = name
    end function

    make_sound()
        return self.name + " says " + self.sound
    end function
end class

class Dog extends Animal
    static kind = "dog"
    tricks = []

    constructor(name)
        super.constructor(name)
        self.sound = "woof"
    end function
end class

rex = Dog.create("Rex")
fido = Dog.create("Fido")
rex.tricks.push("sit")
print rex.make_sound     // Rex says woof
print fido.tricks   // []
print Dog.kind      // dog
print rex isa Animal // 1
```

- **Instance fields** (`tricks = []`) are assigned in the constructor, so every instance gets its own value. A class without a constructor gets one. A class that extends another and has instance fields needs its own constructor, which calls `super.constructor(...)`.
- **`static` fields** are assigned on the class, so all instances share them through `__isa`.
- **`private` members** may only be used in the methods of the class and of classes extending it; the type analyzer reports other uses.
- **`implements Type`** after the class name makes the type analyzer check that the class has the type's members.

A constructor assigns the class's instance fields right after its `super.constructor(...)` statement, or at its start when it doesn't call `super.constructor`. A field therefore replaces the base's field of the same name, and the base's constructor sees the base's values. In a class with instance fields, `super.constructor` must be called once, as a statement of the constructor itself and not inside an `if` or a loop; builds and the type analyzer report other calls.

```
class Base
    kind = "base"
    constructor(x)
        self.x = x
        self.label = self.kind + " " + x
    end function
end class

class Child extends Base
    kind = "child"
    constructor(x)
        super.constructor(x)
    end function
end class

child = Child.create(1)
print child.kind  // child
print child.label // base 1
```

### Exported and anonymous classes

`export class Name` declares the class and adds it to `module.exports`, like `export Name = Name` after the class. A class can also be assigned without a name, as a statement of its own: `name = class` or `object.key = class`, optionally with `extends` and `implements`, up to `end class`. `export name = class` exports it. `class` is only a class at the end of an assignment line or before `extends` or `implements`; `x = class + 1` still reads a variable named `class`, and a class anywhere else, such as `f(class)` followed by a class body, is an error.

```
export class Dog extends Animal
end class

lib = {}
lib.Item = class
    count = 0
end class
```

### Class IDs

Every instance made by `create` or a constructor gets a `classID` field with the name of its class as written, here `"Dog"`. An instance of a subclass gets the subclass's name, also when its constructor calls `super.constructor(...)`. An anonymous class has no ID, so its instances get no `classID`, even when they extend a named class. `new Dog` alone doesn't call the constructor and sets no `classID`.

```
rex = Dog.create("Rex")
print rex.classID  // Dog
print typeof(rex)  // Dog
print rex          // Dog
```

As for game objects, Grey Hack prints a map with a `classID` and returns it from `typeof`, so `print` and `str` show an instance as its class name. `classID` and `__classID` can't be member names in a class body.

### Build output

A build writes `Dog = new Animal` (or `Dog = {}` without `extends`), then `Dog.__classID = "Dog"` (`null` for an anonymous class) and one assignment per method and `static` field. Every constructor starts with `if self.__classID then self.classID = self.__classID`, followed by the constructor's statements up to its `super.constructor(...)` statement, the instance fields and the remaining statements; a class without `extends` and without a constructor gets one with that line and `return self`. An exported class ends with `module.exports.Dog = @Dog`. See [Classes and objects](#guide-classes) for how classes work in GreyScript.

## Types

Types can be written in code with the same type language as doc comments. They only inform the type analyzer and editor: a build removes them, and they don't change what the program does.

```
first = function<T>(items: list<T>): T
    return items[0]
end function
connect = function(ip: string, port: number = 22): map|null
    return {"ip": ip, "port": port}
end function
let retries: number = 3
value = connect("1.2.3.4") as map
print value.port   // 22
print first([5, 6]) // 5
print retries       // 3
```

- **Annotations:** `name: Type` on parameters and `let` variables, `): Type` for the return type and `function<T>` for type parameters. They count like `@param`, `@returns`, `@template` and `@define` in doc comments; a type written both ways is reported.
- **Assertions:** `value as Type` tells the analyzer the value's type, and `value!` that it isn't `null`.
- **Type statements:** `type Id = string|number` and `type Pair<T> = [T, T]` declare aliases. `type Repository extends map` up to `end type` declares a type with members, like `@vtype`: `name: string`, an optional member `timeout?: number`, a `readonly id: Id` and methods such as `find(id: Id, limit?: number): map|null`, where `limit?` may be omitted or `null`. Reading a member a declared type doesn't have, such as `repo.nmae`, is reported with close names; members the program assigns on its values count as its members. A type statement writes no code.
- **Literal types:** `"tcp"|"udp"` or `22|80` accept only those values; comparisons and `switch` cases narrow them, and a `switch` that misses one of them without `else` is reported.
- **Tuple types:** `[string, number]` is a list with those item types.
- **Function types:** `(name: string, count?: number) => string`, where `count?` may be omitted or `null`.
- **Type guards:** a function with the return type `value is Dog` narrows its argument where it's called in a condition, such as `if isDog(pet) then`.

An `enum` name used as a type means the union of its values.

A named class is a type too: `d: Dog` accepts the class and its instances, and hovers name both `Dog`. Since an instance's `typeof` is its `classID`, `typeof(d) == "Dog"` narrows `d` to instances of every class named `Dog` in the program, wherever it's declared, and `typeof(d) == "map"` to values that aren't; when two classes share the name, `typeof` can't tell their instances apart and the test is an `ambiguous-typeof` warning; for an instance made with `new Dog` instead of `create`, which may lack a `classID`, the analyzer assumes either. A class without a name (`x = class`) declares no type, but `x` still works as one through the variable, and its instances stay `"map"`.

```
#import shapes from "shapes.src"   // shapes.src has #import point from "point.src"

class Dog
    sound = "woof"
end class

distance = function(a: Point, b: Point): number   // Point from point.src, through shapes.src
    return ((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2) ^ 0.5
end function
make_sound = function(dog: Dog): string
    return dog.sound
end function
```

- **Where a type is visible:** a file sees the types (`type` statements, `@type`, `@vtype`, `@typedef`, enums and classes) declared in it, in the files it `#include`s or `#include_once`s or that include it, and in the files it loads with `#import`, `import_code` or `#include type`, including what those load in turn. Types of other files of the program are unknown there. The library modules follow the same rule: `#import greybel from "greybel:util"` gives `CommitResult`, while the types of Greybel's internal modules stay inside the library.
- **Own names first:** a type declared in a file, in the files it `#include`s or `#include_once`s or that include it, or in its `#include type` targets takes precedence over a type of the same name that only reaches it through `#import` or `import_code`. A file that imports `greybel:scene` can declare its own `Camera` or `Level`: its annotations mean its own class, while values of the library's class, such as `view.camera`, retain their type, and hovers name it `Camera (greybel:scene)`. A hover names a type of another file with that file whenever the file sees another type of that name.
- **One meaning per name:** two declarations of one name at the same level, such as `type Dog = string` and `class Dog` in one file or in two files it includes, or a declaration named like an API type (`string`, `map`, `shell`, ...), are a `duplicate-declaration` error at each declaration, which names the other's file and line. Two different declarations that a file only reaches through imports are an error where the file uses the name in an annotation (`"Point" can mean Point (a.src) or Point (b.src).`); declaring the type in the file or reading one of them with `#include type` chooses it. One declaration that a file reaches through two imports is no collision.
