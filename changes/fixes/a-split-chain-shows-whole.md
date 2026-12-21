A failure in a chain of calls rustfmt splits over lines showed only the
last call on its line, `↳ expect("overflow")`. It now shows the chain
from its receiver, `↳ price.checked_add(fee).expect("overflow")`.
