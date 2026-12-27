module

public import Mathlib.Analysis.SpecialFunctions.Trigonometric.Bounds
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring
import Mathlib.Tactic.NormNum

/- Mathematical contracts for STKCraft Time. Integers are unbounded and reals
   are exact. Inputs such as leap offsets and EOP values are parameters.
   See docs/reference/ALGORITHMS.md for the implementation and data boundary. -/

@[expose] public section
namespace TimeProofs

-- Epoch, duration, and BDT share the same Euclidean representation.
theorem canonical (t : ℤ) :
    t / 1000000000 * 1000000000 + t % 1000000000 = t ∧
    0 ≤ t % 1000000000 ∧ t % 1000000000 < 1000000000 := by omega

theorem unique_parts (s n s' n' : ℤ)
    (hn : 0 ≤ n ∧ n < 1000000000) (hn' : 0 ≤ n' ∧ n' < 1000000000)
    (h : s * 1000000000 + n = s' * 1000000000 + n') :
    s = s' ∧ n = n' := by omega

theorem checked_seconds (t : ℤ) :
    (-9223372036854775808 ≤ t / 1000000000 ∧ t / 1000000000 < 9223372036854775808) ↔
    -9223372036854775808000000000 ≤ t ∧ t < 9223372036854775808000000000 := by omega

theorem duration_round (t k : ℤ) (hk : 0 < k) :
    let q := t / k
    let r := t % k
    let lo := q * k
    let hi := if r = 0 then lo else (q + 1) * k
    let rounded := if 2 * r ≥ k then (q + 1) * k else lo
    lo ≤ t ∧ t ≤ hi ∧ hi - lo ≤ k ∧ -k < 2 * (rounded - t) ∧ 2 * (rounded - t) ≤ k := by
  have h : t / k * k + t % k = t := by
    exact Int.ediv_mul_add_emod t k
  have h₀ := Int.emod_nonneg t hk.ne'
  have h₁ := Int.emod_lt_of_pos t hk
  dsimp only
  rw [add_mul, one_mul]
  split_ifs <;> omega

theorem series_step (start k i : ℤ) (hk : 0 < k) :
    start + i * k + k = start + (i + 1) * k ∧ start + i * k < start + (i + 1) * k := by
  rw [add_mul, one_mul]
  omega

-- March-based Julian day algorithms on valid calendar dates.
def gregorian (year month day : ℤ) : ℤ :=
  let a := (14 - month) / 12
  let y := year + 4800 - a
  let m := month + 12 * a - 3
  day + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045

def julian (year month day : ℤ) : ℤ :=
  let a := (14 - month) / 12
  let y := year + 4800 - a
  let m := month + 12 * a - 3
  day + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083

theorem calendar_cycles (y m d : ℤ) :
    gregorian (y + 400) m d = gregorian y m d + 146097 ∧
    julian (y + 4) m d = julian y m d + 1461 := by
  unfold gregorian julian
  dsimp only
  omega

theorem calendar_anchors :
    julian 1582 10 4 = 2299160 ∧ gregorian 1582 10 15 = 2299161 ∧
    gregorian 2000 1 1 = 2451545 ∧ gregorian 1980 1 6 = 2444245 ∧
    gregorian 2006 1 1 = 2453737 := by decide

theorem kernel_year (y : ℤ) (hy : 0 ≤ y ∧ y < 100) :
    let full := if y < 69 then 2000 + y else 1900 + y
    1969 ≤ full ∧ full ≤ 2068 ∧ full % 100 = y := by
  dsimp only
  split <;> omega

theorem decimal_digit (a b digit : ℤ) (h : 0 ≤ digit ∧ digit < 10) (hb : b = 10*a + digit) :
    b / 10 = a ∧ b % 10 = digit := by omega

theorem signed_week (t : ℤ) :
    t / 604800000000000 * 604800000000000 + t % 604800000000000 = t ∧
    0 ≤ t % 604800000000000 ∧ t % 604800000000000 < 604800000000000 := by omega

-- The offset between clock readings differs from that between elapsed times.
theorem gnss_origins (tai : ℤ) :
    let gps := (gregorian 1980 1 6 - gregorian 2000 1 1) * 86400 + 19
    let bdt := (gregorian 2006 1 1 - gregorian 2000 1 1) * 86400 + 33
    gps = -630719981 ∧ bdt = 189388833 ∧
    (tai - gps) - (tai - bdt) = 1356 * 604800 + 14 ∧
    (tai - 19) - (tai - 33) = 14 := by
  obtain ⟨_, _, h₀, h₁, h₂⟩ := calendar_anchors
  dsimp only
  rw [h₀, h₁, h₂]
  omega

-- All three permitted leap lengths and the half-open TAI interval.
theorem civil_day (d a b s : ℤ) (step : -1 ≤ b - a ∧ b - a ≤ 1) :
    let first := d * 86400 + a
    let next := (d + 1) * 86400 + b
    (next - first = 86399 ∨ next - first = 86400 ∨ next - first = 86401) ∧
    ((0 ≤ s ∧ s < 86400 + (b - a)) ↔ first ≤ first + s ∧ first + s < next) := by
  dsimp only
  omega

-- Freezing the lookup date is equivalent to intersecting the active
-- entries with the dates that have occurred at the time of the query.
theorem frozen_lookup (entry query freeze : ℤ) :
    entry ≤ min query freeze ↔ entry ≤ query ∧ entry ≤ freeze := le_min_iff

theorem historical_segment (d f start : ℝ) (hf : 0 ≤ f ∧ f < 1)
    (hd : d + 1 ≤ start) : d + f < start := by linarith

theorem historical_inverse (s drift dat : ℝ) (h : 0 ≤ drift) :
    (dat + s * (1 + drift / 86400) - dat) / (1 + drift / 86400) = s := by
  have hp : 0 < 1 + drift / 86400 := by linarith
  apply (div_eq_iff hp.ne').2
  ring

theorem tt_origin (tai : ℝ) :
    tai - (43167 + 816000000 / 1000000000) = tai + 32.184 - 43200 ∧
    tai + 32.184 - 43200 + (43167 + 816000000 / 1000000000) = tai := by
  constructor <;> ring

theorem modified_julian (jdn seconds : ℝ) :
    jdn - 0.5 + seconds / 86400 - 2400000.5 =
    jdn - 2400001 + seconds / 86400 := by ring

-- TTRANS collapses the inserted second to the next formal JD midnight.
theorem formal_leap (d s : ℝ) (h : 86400 ≤ s) :
    (if s > 86400 then 1721425.5 + (d + 1) else 1721425.5 + d + s / 86400) =
      1721425.5 + d + 1 := by
  split <;> linarith

-- A carry after rounding the last label of a day moves to the next date.
theorem calendar_carry (s jump : ℝ) :
    60 + jump ≤ s ↔ 86400 + jump ≤ 23 * 3600 + 59 * 60 + s := by
  constructor <;> intro h <;> linarith

theorem display_round (a k : ℤ) (ha : 0 ≤ a) (hk : 0 < k) :
    let rounded := a / k + (if 2 * (a % k) ≥ k then 1 else 0)
    (-k) < 2 * (rounded * k - a) ∧ 2 * (rounded * k - a) ≤ k ∧ 0 ≤ rounded := by
  have h := Int.ediv_mul_add_emod a k
  have h₀ := Int.emod_nonneg a hk.ne'
  have h₁ := Int.emod_lt_of_pos a hk
  have h₂ := Int.ediv_nonneg ha hk.le
  dsimp only
  split <;> simp only [add_mul, zero_mul, one_mul] <;> omega

-- WGC uses a truncated signed count in its unsaturated whole-second range.
theorem wgc_input_wrap (w : ℤ) :
    let seconds := w * 604800
    let wrapped := (seconds + 2147483648) % 4294967296 - 2147483648
    (-2147483648) ≤ wrapped ∧ wrapped < 2147483648 ∧
    (wrapped = seconds ↔ -3550 ≤ w ∧ w ≤ 3550) := by
  dsimp only
  omega

theorem wgc_week (t : ℤ) :
    (if 0 ≤ t then t / 604800 else -((-t) / 604800)) * 604800 +
    (if 0 ≤ t then t % 604800 else -((-t) % 604800)) = t := by
  split <;> omega

noncomputable section

-- IAU B1.9 (2000) and B3 (2006). Time is in seconds from J2000.
def coordinate (x l bias : ℝ) : ℝ :=
  let r := l / (1 - l)
  x + (x * r + ((2451545 - 2443144.5003725) * r * 86400 - bias * (1 + r)))

theorem coordinate_inverse (x l bias : ℝ) (h : l < 1) :
    let r := l / (1 - l)
    let offset := (2451545 - 2443144.5003725) * r * 86400 - bias * (1 + r)
    (coordinate x l bias - offset) / (1 + r) = x ∧
    coordinate x l bias - l * (coordinate x l bias +
      (2451545 - 2443144.5003725) * 86400) + bias = x := by
  have hd : 1 - l ≠ 0 := by linarith
  have hr : 1 + l / (1 - l) ≠ 0 := by
    have he : (1 + l / (1 - l)) * (1 - l) = 1 := by
      rw [add_mul, div_mul_cancel₀ _ hd]
      ring
    intro hz
    rw [hz, zero_mul] at he
    exact zero_ne_one he
  unfold coordinate
  dsimp only
  constructor
  · apply (div_eq_iff hr).2
    ring
  · field_simp
    ring

theorem iau_rates :
    (0 : ℝ) < 0.0000000006969290134 ∧ (0.0000000006969290134 : ℝ) < 1 ∧
    (0 : ℝ) < 0.00000001550519768 ∧ (0.00000001550519768 : ℝ) < 1 ∧
    (-0.0000655 : ℝ) = -655 / 10000000 := by norm_num

-- The exact LSK model, with arbitrary phase. A contraction bound applies
-- to the bundled decimal parameters only.
def anomaly (m0 m1 eb t : ℝ) : ℝ :=
  (m0 + m1 * t) + eb * Real.sin (m0 + m1 * t)

def periodic (k m0 m1 eb t : ℝ) : ℝ := k * Real.sin (anomaly m0 m1 eb t)

theorem periodic_bound (k m0 m1 eb t : ℝ) :
    |periodic k m0 m1 eb t| ≤ |k| := by
  rw [periodic, abs_mul]
  exact mul_le_of_le_one_right (abs_nonneg _) (Real.abs_sin_le_one _)

theorem periodic_lipschitz (k m0 m1 eb x y : ℝ) :
    |periodic k m0 m1 eb x - periodic k m0 m1 eb y| ≤
    |k| * ((1 + |eb|) * |m1|) * |x - y| := by
  have hm : |m0 + m1 * x - (m0 + m1 * y)| = |m1| * |x - y| := by
    rw [add_sub_add_left_eq_sub, ← mul_sub, abs_mul]
  have hs := Real.abs_sin_sub_sin_le (m0 + m1 * x) (m0 + m1 * y)
  rw [hm] at hs
  have he : |anomaly m0 m1 eb x - anomaly m0 m1 eb y| ≤
      (1 + |eb|) * |m1| * |x - y| := by
    unfold anomaly
    rw [add_sub_add_comm, ← mul_sub eb]
    refine (abs_add_le _ _).trans ?_
    rw [hm, abs_mul]
    exact (add_le_add (le_refl _) (mul_le_mul_of_nonneg_left hs (abs_nonneg eb))).trans_eq
      (by ring)
  unfold periodic
  rw [← mul_sub, abs_mul, mul_assoc]
  exact mul_le_mul_of_nonneg_left ((Real.abs_sin_sub_sin_le _ _).trans he) (abs_nonneg _)

theorem implicit_et_unique (k m0 m1 eb tt x y : ℝ)
    (hq : |k| * ((1 + |eb|) * |m1|) < 1)
    (hx : tt + periodic k m0 m1 eb x = x)
    (hy : tt + periodic k m0 m1 eb y = y) : x = y := by
  by_contra h
  have hd : 0 < |x - y| := abs_pos.mpr (sub_ne_zero.mpr h)
  have heq : periodic k m0 m1 eb x - periodic k m0 m1 eb y = x - y := by linarith
  have bound := periodic_lipschitz k m0 m1 eb x y
  rw [heq] at bound
  exact (not_lt_of_ge bound) (mul_lt_of_lt_one_left hd hq)

def periodicSlope (k m0 m1 eb t : ℝ) : ℝ :=
  k * Real.cos (anomaly m0 m1 eb t) * (1 + eb * Real.cos (m0 + m1 * t)) * m1

theorem periodic_hasDerivAt (k m0 m1 eb t : ℝ) :
    HasDerivAt (periodic k m0 m1 eb) (periodicSlope k m0 m1 eb t) t := by
  have hm : HasDerivAt (fun x : ℝ => m0 + m1 * x) m1 t := by
    simpa using (((hasDerivAt_id' t).const_mul m1).const_add m0)
  have h := ((hm.add (hm.sin.const_mul eb)).sin.const_mul k)
  unfold periodicSlope anomaly
  convert h using 1
  · rfl
  · simp only [Pi.add_apply]
    ring

-- Conditional on differentiability of the real solution, with a constant
-- TT-TAI offset. The derivative is for physical rates, not rounded output.
theorem implicit_et_rate (k m0 m1 eb offset t d : ℝ) (e : ℝ → ℝ)
    (he : HasDerivAt e d t)
    (hf : ∀ x, x + offset + periodic k m0 m1 eb (e x) = e x) :
    d = 1 / (1 - periodicSlope k m0 m1 eb (e t)) := by
  have h := ((hasDerivAt_id' t).add_const offset).add
    ((periodic_hasDerivAt k m0 m1 eb (e t)).comp t he)
  change HasDerivAt (fun x => x + offset + periodic k m0 m1 eb (e x)) _ t at h
  rw [funext hf] at h
  have hprod : d * (1 - periodicSlope k m0 m1 eb (e t)) = 1 := by
    linarith [h.unique he]
  have hn : 1 - periodicSlope k m0 m1 eb (e t) ≠ 0 := by
    intro hz
    rw [hz, mul_zero] at hprod
    exact zero_ne_one hprod
  exact (eq_div_iff hn).mpr hprod

theorem naif_contraction (x y : ℝ) :
    let f := periodic 0.001657 6.239996 0.000000199096871 0.01671
    |f x - f y| ≤ 0.000000000336 * |x - y| := by
  apply (periodic_lipschitz _ _ _ _ x y).trans
  exact mul_le_mul_of_nonneg_right (by norm_num) (abs_nonneg _)

-- Applies to both inverse iteration and forward legacy iteration by
-- choosing the signed correction. The fixed point must satisfy the model.
theorem iteration_error (f : ℝ → ℝ) (target exactValue q : ℝ)
    (hq : 0 ≤ q) (hl : ∀ x y, |f x - f y| ≤ q * |x - y|)
    (h : target + f exactValue = exactValue) (n : ℕ) :
    |(fun x => target + f x)^[n] target - exactValue| ≤ q ^ n * |target - exactValue| := by
  induction n with
  | zero => simp
  | succ n ih =>
    rw [Function.iterate_succ_apply', pow_succ', mul_assoc]
    refine le_trans ?_ (mul_le_mul_of_nonneg_left ih hq)
    change |target + f _ - exactValue| ≤ _
    rw [show ∀ z, target + z - exactValue = z - f exactValue from by intro z; linarith]
    exact hl _ _

-- For a forward UNITIM value the true preimage is known. This is a
-- truncation bound, independent of any floating-point roundoff budget.
theorem unitim_inverse_three (t : ℝ) :
    let f := periodic 0.001657 6.239996 0.000000199096871 0.01671
    let et := t + f t
    |(fun x => et - f x)^[3] et - t| ≤ 0.000000000336 ^ 3 * 0.001657 := by
  let f := periodic 0.001657 6.239996 0.000000199096871 0.01671
  have hb : |t + f t - t| ≤ 0.001657 := by
    rw [add_sub_cancel_left]
    simpa only [abs_of_pos (by norm_num : (0 : ℝ) < 0.001657)] using
      periodic_bound 0.001657 6.239996 0.000000199096871 0.01671 t
  have hl : ∀ x y, |-f x - -f y| ≤ 0.000000000336 * |x-y| := by
    intro x y
    rw [neg_sub_neg, abs_sub_comm]
    exact naif_contraction x y
  exact (iteration_error (fun x => -f x) (t + f t) t _ (by norm_num) hl
    (by ring) 3).trans (mul_le_mul_of_nonneg_left hb (by norm_num))

theorem compact_bound (g : ℝ) :
    |0.001658 * Real.sin g + 0.000014 * Real.sin (2*g)| ≤ 0.001672 := by
  refine (abs_add_le _ _).trans ?_
  rw [abs_mul, abs_mul]
  norm_num
  linarith [Real.abs_sin_le_one g, Real.abs_sin_le_one (2*g)]

-- Each Fairhead band is a sum of rows with this form.
def harmonic (t : ℝ) (row : ℝ × ℝ × ℝ) :=
  row.1 * Real.sin (row.2.1 * t + row.2.2)

theorem band_bound (rows : List (ℝ × ℝ × ℝ)) (t : ℝ) :
    |(rows.map (harmonic t)).sum| ≤ (rows.map (fun r => |r.1|)).sum := by
  induction rows with
  | nil => simp
  | cons a rest ih =>
    simp only [List.map_cons, List.sum_cons]
    refine (abs_add_le _ _).trans (add_le_add ?_ ih)
    rw [harmonic, abs_mul]
    exact mul_le_of_le_one_right (abs_nonneg _) (Real.abs_sin_le_one _)

theorem fairhead_horner (t w₀ w₁ w₂ w₃ w₄ jpl : ℝ) :
    t * (t * (t * (t * w₄ + w₃) + w₂) + w₁) + w₀ + jpl =
    w₀ + w₁*t + w₂*t^2 + w₃*t^3 + w₄*t^4 + jpl := by ring

theorem jpl_adjustment (t a b c d : ℝ) (ht : |t| ≤ 0.05) :
    |0.00000000065 * Real.sin a + 0.00000000033 * Real.sin b -
     0.00000000196 * Real.sin c - 0.00000000173 * Real.sin d +
     0.00000003638 * t * t| ≤ 0.00001 := by
  obtain ⟨lo, hi⟩ := abs_le.mp ht
  have h₀ := mul_nonneg (sub_nonneg.mpr hi) (sub_nonneg.mpr lo)
  have ha := abs_le.mp (Real.abs_sin_le_one a)
  have hb := abs_le.mp (Real.abs_sin_le_one b)
  have hc := abs_le.mp (Real.abs_sin_le_one c)
  have hd := abs_le.mp (Real.abs_sin_le_one d)
  rw [abs_le]
  constructor <;> linarith [sq_nonneg t]

theorem fairhead_bound (t w₀ w₁ w₂ w₃ w₄ jpl : ℝ) (ht : |t| ≤ 0.05)
    (hw : |w₀| + |w₁| + |w₂| + |w₃| + |w₄| ≤ 0.00199)
    (hj : |jpl| ≤ 0.00001) :
    |t * (t * (t * (t * w₄ + w₃) + w₂) + w₁) + w₀ + jpl| ≤ 0.002 := by
  have step (a b : ℝ) : |t * a + b| ≤ |a| + |b| := by
    apply (abs_add_le _ _).trans
    rw [abs_mul]
    exact add_le_add (mul_le_of_le_one_left (abs_nonneg _) (by linarith)) (le_refl _)
  apply (abs_add_le _ _).trans
  linarith [step w₄ w₃, step (t*w₄+w₃) w₂, step (t*(t*w₄+w₃)+w₂) w₁,
    step (t*(t*(t*w₄+w₃)+w₂)+w₁) w₀]

theorem split_date (a b : ℝ) (h : 2433282.5 ≤ a + b ∧ a + b ≤ 2469807.5) :
    |((a - 2451545) + b) / 365250| ≤ 0.05 := by
  rw [abs_le]
  constructor <;> linarith

-- The ten topocentric terms are linear in u and v, for every choice
-- of their phases. The coefficients here are in units of 10^-10 seconds/km.
def observer (u v : ℝ) (p : Fin 10 → ℝ) :=
  (0.00029 * u * p 0 + 0.00100 * u * p 1 + 0.00133 * u * p 2 +
   0.00133 * u * p 3 - 0.00229 * u * p 4 - 0.02200 * v * p 5 +
   0.05312 * u * p 6 - 0.13677 * u * p 7 - 1.31840 * v * p 8 +
   3.17679 * u * p 9) / 10000000000

theorem geocenter (p : Fin 10 → ℝ) : observer 0 0 p = 0 := by simp [observer]

theorem observer_linear (k u v : ℝ) (p : Fin 10 → ℝ) :
    observer (k * u) (k * v) p = k * observer u v p := by unfold observer; ring

-- DUT1 evaluated on the TAI axis. A and B are the offsets TAI-UTC
-- at the endpoints, Q at the query. The equivalent form avoids cancellation.
def dut (a b A B Q f : ℝ) : ℝ :=
  (a + (Q - A)) + f * ((b + (Q - B)) - (a + (Q - A)))

theorem leap_interpolation (a b A B Q f : ℝ) :
    dut a b A B Q f - Q = (1-f) * (a-A) + f * (b-B) := by unfold dut; ring

-- The raw MJD interpolator blends the offset jump into the day.
theorem raw_interpolation_bias (a b A B f : ℝ) :
    (a + f * (b - a)) - dut a b A B A f = f * (B-A) := by unfold dut; ring

theorem dut_endpoints (a b A B : ℝ) :
    dut a b A B A 0 = a ∧ dut a b A B B 1 = b := by
  unfold dut
  constructor <;> ring

theorem dut_convex (a b A B Q f : ℝ) (hf : 0 ≤ f ∧ f ≤ 1) :
    min (a-A) (b-B) ≤ dut a b A B Q f - Q ∧
    dut a b A B Q f - Q ≤ max (a-A) (b-B) := by
  rw [leap_interpolation]
  have h := sub_nonneg.mpr hf.2
  constructor
  · have h₁ := mul_le_mul_of_nonneg_left (min_le_left (a-A) (b-B)) h
    have h₂ := mul_le_mul_of_nonneg_left (min_le_right (a-A) (b-B)) hf.1
    linarith
  · have h₁ := mul_le_mul_of_nonneg_left (le_max_left (a-A) (b-B)) h
    have h₂ := mul_le_mul_of_nonneg_left (le_max_right (a-A) (b-B)) hf.1
    linarith

theorem sclk_segment (ticks origin seconds rate scale : ℝ)
    (hr : rate ≠ 0) (hs : scale ≠ 0) :
    origin + (1 / (rate / scale)) *
      ((seconds + (rate / scale) * (ticks - origin)) - seconds) = ticks := by
  field_simp
  ring

theorem sclk_partition (start stop total raw : ℤ)
    (hr : start ≤ raw ∧ raw ≤ stop) :
    total ≤ total + raw - start ∧ total + raw - start ≤ total + stop - start ∧
    start + (total + raw - start - total) = raw := by omega

theorem sclk_radix (n k : ℤ) (hk : 0 < k) :
    n / k * k + n % k = n ∧ 0 ≤ n % k ∧ n % k < k := by
  rw [Int.ediv_mul_add_emod]
  exact ⟨rfl, Int.emod_nonneg n hk.ne', Int.emod_lt_of_pos n hk⟩

end
end TimeProofs
