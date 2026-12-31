pub const TALK: &str = "class Cat
\tconstructor(name)
\t\tself.name = name
\tend function

\t|describe()
\t\treturn self.name + \" mews\"
\tend function
end class

class Robot
\tconstructor(id)
\t\tself.id = id
\tend function

\t|describe()
\t\treturn \"unit \" + self.id + \" beeps\"
\tend function
end class

talk = function(thing)
\treturn thing.descr|ibe
end function

print talk(Cat.create(\"Tom\"))
print talk(Robot.create(7))";

pub const COMBATANTS: &str = "class Combatant
  strike(target)
    return target.wound(1)
  end function
end class
class Enemy extends Combatant
  |wound(damage)
    return \"enemy \" + damage
  end function
end class
class Character extends Combatant
  |wound(damage)
    return \"character \" + damage
  end function
end class
print Enemy.create.strike(Character.create)
print Character.create.strike(Enemy.create)";

pub const TWO_CALLS: &str = "class Cat
  |describe()
    return \"mew\"
  end function
end class
class Robot
  describe()
    return \"beep\"
  end function
end class
class Parrot
  |describe()
    return \"squawk\"
  end function
end class
first = function(thing)
  return thing.describe
end function
second = function(thing)
  return thing.describe
end function
print first(Cat.create)
print first(Robot.create)
print second(Robot.create)
print second(Parrot.create)";

pub const UNION: &str = "class Cat
  describe()
    return \"mew\"
  end function
end class
class Robot
  describe()
    return \"beep\"
  end function
end class
// @param {Cat|Robot} thing
talk = function(thing)
  return thing.describe
end function";

pub const BASE_CALL: &str = "class Base
  act()
    return self.describe
  end function
end class
class Cat extends Base
  |describe()
    return \"mew\"
  end function
end class
class Robot extends Base
  describe()
    return \"beep\"
  end function
end class
print Cat.create.act";

pub const SEPARATE_CALLS: &str = "class Cat
  |describe()
    return \"mew\"
  end function
end class
class Robot
  describe()
    return \"beep\"
  end function
end class
print Cat.create.describe
print Robot.create.describe";

pub const UNKNOWN_RECEIVER: &str = "class Cat
  |describe()
    return \"mew\"
  end function
end class
class Robot
  describe()
    return \"beep\"
  end function
end class
talk = function(thing)
  return thing.describe
end function
print Cat.create.describe
print Robot.create.describe";

pub const BUILTIN_CALL: &str = "class Stack
  constructor
    self.items = []
  end function
  |push(value)
    self.items.push(value)
  end function
end class
add = function(target, value)
  target.push(value)
end function
add(Stack.create, 1)
add([], 2)
numbers = [1]
numbers.push(3)";

pub const BUILTIN_UNION: &str = "class Stack
  push(value)
    return value
  end function
end class
// @param {Stack|list} target
add = function(target, value)
  target.push(value)
end function";
