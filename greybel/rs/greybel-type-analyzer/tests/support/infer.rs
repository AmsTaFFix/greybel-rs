pub const FUNCTION_LOCALS: &str = "test = function(foo = 123)
            foo = \"test\"
            bar = foo
            return bar
        end function
        result = test";
