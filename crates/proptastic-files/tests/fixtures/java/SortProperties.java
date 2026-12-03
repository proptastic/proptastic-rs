package com.example;

import static io.proptastic.Proptastic.*;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

class SortProperties {
  @Test
  void sortKeepsSize() {
    forAll(lists(integers()))
        .check(
            xs -> {
              classify(xs.isEmpty(), "empty");
              target(xs.size());
              var sorted = new ArrayList<>(xs);
              Collections.sort(sorted);
              assertEquals(xs.size(), sorted.size());
            });
  }

  @Test
  void smallNumbersOnly() {
    forAll(integers()).check(x -> assertTrue(x < 100, "too big"));
  }

  @Test
  void keptUnderItsOwnId() {
    forAll(lists(integers())).id("sum.small").check(xs -> assertTrue(xs.size() < 3));
  }

  @Test
  void pinnedExampleFails() {
    forAll(integers()).example(5).check(x -> assertTrue(x != 5));
  }

  @Test
  void passesOnExamplesAlone() {
    forAll(integers()).example(1).tries(0).check(x -> assertTrue(x > 0));
  }

  void unused(List<Integer> xs) {}
}
