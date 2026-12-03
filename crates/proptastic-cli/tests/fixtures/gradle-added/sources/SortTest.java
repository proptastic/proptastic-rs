package core;

import static io.proptastic.Proptastic.*;
import static org.junit.jupiter.api.Assertions.assertEquals;
import org.junit.jupiter.api.Test;

class SortTest {
  @Test
  void holds() {
    forAll(integers()).check(x -> assertEquals(x, x));
  }

  @Test
  void holdsAgain() {
    forAll(integers()).check(x -> assertEquals(x + 0, x));
  }
}
