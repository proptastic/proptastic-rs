package calendar;

import static io.proptastic.Proptastic.classify;
import static io.proptastic.Proptastic.forAll;
import static io.proptastic.Proptastic.integers;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class CalendarTest {
  @Test
  void followsTheLeapYearRule() {
    forAll(integers().atLeast(1).atMost(3_000))
        .follows(LeapYearModel.process(), Calendar::isLeap);
  }

  @Test
  void everyMonthHasAtLeast28Days() {
    forAll(integers().atLeast(1).atMost(12), integers().atLeast(1).atMost(3_000))
        .check(
            (month, year) -> {
              classify(month == 2, "february");
              assertTrue(Calendar.daysIn(month, year) >= 28);
            });
  }

  @Test
  void novemberHas30Days() {
    forAll(integers().atLeast(1).atMost(3_000))
        .check(year -> assertTrue(Calendar.daysIn(11, year) == 30, "November has 30 days"));
  }
}
