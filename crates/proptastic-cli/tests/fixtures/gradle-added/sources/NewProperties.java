package core;

import static io.proptastic.Proptastic.*;
import static org.junit.jupiter.api.Assertions.assertEquals;
import org.junit.jupiter.api.Test;

class NewProperties {
  @Test
  void added() {
    forAll(integers()).check(x -> assertEquals(x, x));
  }
}
