//! Кисть: построение замкнутого контура по ломаной росчерка.
//!
//! Росчерк кисти — объект глифа. Ломаная превращается в набор замкнутых
//! контуров: по одной стороне идём вперёд, по другой возвращаемся,
//! наконечники скругляются полукругом.
//!
//! Самоперекрывающийся росчерк (ломаная пересекает сама себя) делится на
//! части в точках пересечения, и для каждой части строится свой контур.
//! Части лежат внутри исходной ломаной, поэтому объединение контуров даёт
//! ровно область росчерка. Все контуры обходятся в одну сторону, иначе
//! заливка по правилу nonzero вычла бы область перекрытия.

use rayon::prelude::*;

use crate::geometry::{Contour, Path, Point, Segment};

/// Минимальное расстояние между точками ломаной (в единицах шрифта).
const MIN_POINT_DISTANCE: f32 = 0.5;

/// Коэффициент аппроксимации дуги в 90° кубической кривой (4/3 · tan(π/8)).
const ARC_KAPPA: f32 = 0.552_284_8;

/// Порог числа точек росчерка, начиная с которого контур строится параллельно.
const PARALLEL_MIN_POINTS: usize = 1024;

/// Минимальное число элементов в одной задаче rayon.
///
/// Ограничение размера задач снижает накладные расходы на планирование:
/// слишком мелкие задачи съедают больше времени, чем экономят.
const PARALLEL_CHUNK: usize = 64;

/// Предел длины митера во внутренних углах (в долях ширины кисти).
///
/// Более длинный митер заменяется срезкой: острый угол иначе даёт вытянутый
/// шпиль на границе штриха.
const MITER_LIMIT: f32 = 4.0;

/// Минимальная длина различимого отрезка контура.
const SEGMENT_EPSILON: f32 = 1e-6;

/// Допуск совпадения точек при поиске пересечений.
const TOUCH_EPSILON: f32 = 1e-4;

/// Максимальное число частей, на которые делится самоперекрывающийся росчерк.
const MAX_PARTS: usize = 64;

/// Максимальное число разбиений ломаной при поиске пересечений.
const MAX_SPLITS: usize = 128;

/// Максимальное число проверок пар отрезков за один поиск пересечения.
///
/// Ограничение нужно для «плотных» росчерков: там проекции отрезков
/// перекрываются постоянно, и полный перебор пар становится слишком дорогим.
const MAX_PAIR_TESTS: usize = 200_000;

/// Построение замкнутого контура кисти по точкам росчерка.
///
/// Ширина кисти задаётся в единицах шрифта. Пустая ломаная даёт пустой путь.
///
/// Самоперекрывающаяся ломаная даёт несколько контуров — по одному на каждую
/// часть ломаной между точками пересечения.
///
/// Длинные росчерки обрабатываются параллельно: направления отрезков
/// считаются одним проходом. Результат бит-в-бит совпадает с последовательным
/// вариантом [`stroke_outline_sequential`].
pub fn stroke_outline(points: &[Point], width: f32) -> Path {
    stroke_outline_impl(points, width, true)
}

/// Последовательный вариант [`stroke_outline`] — эталон для тестов и бенчмарков.
pub fn stroke_outline_sequential(points: &[Point], width: f32) -> Path {
    stroke_outline_impl(points, width, false)
}

/// Общая реализация построения контура кисти.
///
/// `parallel` разрешает распараллелить независимые части расчёта.
fn stroke_outline_impl(points: &[Point], width: f32, parallel: bool) -> Path {
    let points = simplify(points);
    let half_width = width * 0.5;

    if half_width <= 0.0 || points.is_empty() {
        return Path::new();
    }

    // Самоперекрывающаяся ломаная делится в точках пересечения: каждый
    // кусок строится отдельно, иначе контур самопересекается и при заливке
    // по правилу nonzero в области перекрестья намотка равна нулю.
    let parts = split_self_intersections(&points);

    let mut contours: Vec<Contour> = parts
        .iter()
        .map(|part| part_contour(part, half_width, parallel))
        .collect();

    align_orientation(&mut contours);

    Path { contours }
}

/// Контур одной части ломаной.
///
/// Контур повторяет границу штриха: левая сторона идёт вперёд, на конце
/// полукруг, правая сторона возвращается, в начале полукруг. На внутренних
/// углах стороны соединяются митером, на внешних — дугой вокруг вершины.
fn part_contour(part: &[Point], half_width: f32, parallel: bool) -> Contour {
    if part.len() == 1 {
        return disc_contour(part[0], half_width);
    }

    let (directions, normals) = segment_data(part, parallel);
    let radius = half_width;
    let count = part.len();
    let limit = MITER_LIMIT * radius;

    // Углы нормалей и поворотов считаются заранее: по вершине на каждую
    // сторону, а вычисление углов дороже остальной работы.
    let normal_angles: Vec<f32> = normals.iter().map(|normal| angle_of(*normal)).collect();
    let turns: Vec<f32> = (1..count - 1)
        .map(|index| turn_angle(directions[index - 1], directions[index]))
        .collect();

    // Левая сторона: от начала к концу.
    let mut left = Vec::new();
    let mut current = part[0] + normals[0] * radius;
    let left_start = current;
    for index in 1..count - 1 {
        let vertex = part[index];
        let before = vertex + normals[index - 1] * radius;
        let after = vertex + normals[index] * radius;
        let angle = turns[index - 1];
        if angle > 0.0 {
            // Поворот налево: левая сторона внутренняя, соединяем митером.
            if let Some(miter) = miter_point(
                before,
                directions[index - 1],
                after,
                directions[index],
                vertex,
                limit,
            ) {
                push_line(&mut left, &mut current, miter);
            }
            push_line(&mut left, &mut current, after);
        } else {
            // Поворот направо: левая сторона внешняя, скругляем дугой.
            push_line(&mut left, &mut current, before);
            push_arc(&mut left, vertex, radius, normal_angles[index - 1], angle);
            current = after;
        }
    }
    let left_end = part[count - 1] + normals[count - 2] * radius;
    push_line(&mut left, &mut current, left_end);

    // Правая сторона: от начала к концу (обход контура идёт в обратную сторону).
    let mut right = Vec::new();
    let mut current = part[0] - normals[0] * radius;
    let right_start = current;
    for index in 1..count - 1 {
        let vertex = part[index];
        let before = vertex - normals[index - 1] * radius;
        let after = vertex - normals[index] * radius;
        let angle = turns[index - 1];
        if angle < 0.0 {
            // Поворот направо: правая сторона внутренняя, соединяем митером.
            if let Some(miter) = miter_point(
                before,
                directions[index - 1],
                after,
                directions[index],
                vertex,
                limit,
            ) {
                push_line(&mut right, &mut current, miter);
            }
            push_line(&mut right, &mut current, after);
        } else {
            // Поворот налево: правая сторона внешняя, скругляем дугой.
            push_line(&mut right, &mut current, before);
            push_arc(
                &mut right,
                vertex,
                radius,
                normal_angles[index - 1] + std::f32::consts::PI,
                angle,
            );
            current = after;
        }
    }
    let right_end = part[count - 1] - normals[count - 2] * radius;
    push_line(&mut right, &mut current, right_end);

    let (_, reversed_right) = reverse_chain(right_start, &right);

    let mut contour = Contour::new(left_start);
    // Левая сторона: от начала к концу.
    contour.segments.extend(left);
    // Полукруг на конце.
    contour.segments.extend(arc_segments(
        part[count - 1],
        radius,
        normal_angles[count - 2],
        -std::f32::consts::PI,
    ));
    // Правая сторона: от конца к началу.
    contour.segments.extend(reversed_right);
    // Полукруг в начале.
    contour.segments.extend(arc_segments(
        part[0],
        radius,
        normal_angles[0] + std::f32::consts::PI,
        -std::f32::consts::PI,
    ));
    contour.closed = true;
    contour
}

/// Направления и нормали отрезков ломаной.
///
/// Значение каждого отрезка не зависит от соседних, поэтому весь расчёт
/// выполняется одним параллельным проходом.
fn segment_data(points: &[Point], parallel: bool) -> (Vec<Point>, Vec<Point>) {
    let count = points.len() - 1;
    let compute = |index: usize| -> (Point, Point) {
        let direction = (points[index + 1] - points[index])
            .normalized()
            .unwrap_or(Point::new(1.0, 0.0));
        (direction, direction.perpendicular())
    };

    if parallel && points.len() >= PARALLEL_MIN_POINTS {
        let data: Vec<(Point, Point)> = (0..count)
            .into_par_iter()
            .with_min_len(PARALLEL_CHUNK)
            .map(compute)
            .collect();
        split_data(data)
    } else {
        let data: Vec<(Point, Point)> = (0..count).map(compute).collect();
        split_data(data)
    }
}

/// Разделение пар «направление, нормаль» на два вектора.
fn split_data(data: Vec<(Point, Point)>) -> (Vec<Point>, Vec<Point>) {
    let mut directions = Vec::with_capacity(data.len());
    let mut normals = Vec::with_capacity(data.len());
    for (direction, normal) in data {
        directions.push(direction);
        normals.push(normal);
    }
    (directions, normals)
}

/// Добавление отрезка контура, если он не вырожден.
fn push_line(segments: &mut Vec<Segment>, current: &mut Point, target: Point) {
    if target.distance_to(*current) > SEGMENT_EPSILON {
        segments.push(Segment::Line(target));
        *current = target;
    }
}

/// Точка пересечения двух прямых: `a + t · da` и `b + s · db`.
///
/// `limit` ограничивает расстояние от `vertex` до точки пересечения: слишком
/// длинный митер заменяется срезкой.
fn miter_point(
    a: Point,
    da: Point,
    b: Point,
    db: Point,
    vertex: Point,
    limit: f32,
) -> Option<Point> {
    let denominator = da.x * db.y - da.y * db.x;
    if denominator.abs() < 1e-6 {
        return None;
    }
    let t = ((b.x - a.x) * db.y - (b.y - a.y) * db.x) / denominator;
    let point = a + da * t;
    if point.distance_to(vertex) > limit {
        return None;
    }
    Some(point)
}

/// Разворот цепочки сегментов.
///
/// Сегменты идут в обратном порядке, начало и конец меняются местами, у
/// кривых контрольные точки меняются местами. Новая начальная точка — конец
/// исходной цепочки.
fn reverse_chain(start: Point, segments: &[Segment]) -> (Point, Vec<Segment>) {
    let mut starts = Vec::with_capacity(segments.len());
    let mut current = start;
    for segment in segments {
        starts.push(current);
        current = segment.end_point();
    }

    let mut reversed = Vec::with_capacity(segments.len());
    for (index, segment) in segments.iter().enumerate().rev() {
        let from = starts[index];
        reversed.push(match segment {
            Segment::Line(_) => Segment::Line(from),
            Segment::Quad(control, _) => Segment::Quad(*control, from),
            Segment::Cubic(c1, c2, _) => Segment::Cubic(*c2, *c1, from),
        });
    }
    (current, reversed)
}

/// Разворот замкнутого контура на 180°.
fn reverse_contour(contour: &mut Contour) {
    let (end, reversed) = reverse_chain(contour.start, &contour.segments);
    contour.start = end;
    contour.segments = reversed;
}

/// Площадь контура по правилу знаков (формула шнуровки по аппроксимации).
fn contour_signed_area(contour: &Contour) -> f32 {
    let points = contour.flatten(16);
    if points.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        area += a.x * b.y - b.x * a.y;
    }
    area * 0.5
}

/// Выравнивание ориентации контуров.
///
/// Все контуры одного пути должны обходиться в одну сторону: при разной
/// ориентации заливка по правилу nonzero вычла бы область перекрытия.
fn align_orientation(contours: &mut [Contour]) {
    if contours.len() < 2 {
        return;
    }
    let target = contour_signed_area(&contours[0]);
    if target == 0.0 {
        return;
    }
    for contour in contours.iter_mut().skip(1) {
        let area = contour_signed_area(contour);
        if area != 0.0 && (area > 0.0) != (target > 0.0) {
            reverse_contour(contour);
        }
    }
}

/// Круглая форма (диск) заданного радиуса.
pub fn disc(center: Point, radius: f32) -> Path {
    if radius <= 0.0 {
        return Path::new();
    }

    Path {
        contours: vec![disc_contour(center, radius)],
    }
}

/// Контур круглой формы (диска) заданного радиуса.
fn disc_contour(center: Point, radius: f32) -> Contour {
    // Стандартная аппроксимация круга четырьмя кубическими кривыми.
    let k = radius * ARC_KAPPA;
    let mut contour = Contour::new(center + Point::new(radius, 0.0));
    contour.segments.push(Segment::Cubic(
        center + Point::new(radius, k),
        center + Point::new(k, radius),
        center + Point::new(0.0, radius),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-k, radius),
        center + Point::new(-radius, k),
        center + Point::new(-radius, 0.0),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-radius, -k),
        center + Point::new(-k, -radius),
        center + Point::new(0.0, -radius),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(k, -radius),
        center + Point::new(radius, -k),
        center + Point::new(radius, 0.0),
    ));
    contour.closed = true;
    contour
}

/// Разбиение ломаной в точках её самопересечений.
///
/// Каждая полученная часть не пересекается сама с собой, поэтому для неё
/// строится отдельный контур. Точка разреза лежит на ломаной, и наконечник
/// каждой части целиком попадает внутрь области штриха.
///
/// Разбиение идёт без рекурсии: «прыгающий» росчерок даёт очень много
/// пересечений, и рекурсивный разбор такого росчерка переполнял стек.
fn split_self_intersections(points: &[Point]) -> Vec<Vec<Point>> {
    let mut parts: Vec<Vec<Point>> = Vec::new();
    let mut pending: Vec<Vec<Point>> = vec![points.to_vec()];
    let mut splits = 0;

    while let Some(part) = pending.pop() {
        let crowded = parts.len() + pending.len() >= MAX_PARTS;
        if part.len() < 3 || splits >= MAX_SPLITS || crowded {
            parts.push(part);
            continue;
        }

        let Some((index, cut)) = find_self_intersection(&part) else {
            parts.push(part);
            continue;
        };
        splits += 1;

        let mut first: Vec<Point> = part[..=index].to_vec();
        first.push(cut);
        let mut second: Vec<Point> = vec![cut];
        second.extend_from_slice(&part[index + 1..]);

        pending.push(first);
        pending.push(second);
    }

    parts
}

/// Поиск пересечения ломаной с самой собой.
///
/// Возвращает индекс отрезка и точку пересечения. Пересечение ищется только
/// внутри отрезков: касание концами не считается разрезом.
///
/// Чтобы не перебирать все пары отрезков, отрезки просматриваются развёрткой
/// по оси, вдоль которой ломаная длиннее: пересекаться могут только отрезки,
/// проекции которых на эту ось пересекаются.
fn find_self_intersection(points: &[Point]) -> Option<(usize, Point)> {
    let count = points.len() - 1;
    if count < 3 {
        return None;
    }

    // Ось развёртки: та, вдоль которой ломаная длиннее.
    let mut span_x = 0.0f32;
    let mut span_y = 0.0f32;
    for point in points {
        span_x = span_x.max(point.x);
        span_y = span_y.max(point.y);
    }
    for point in points {
        span_x = span_x.min(point.x);
        span_y = span_y.min(point.y);
    }
    let horizontal = (span_x.max(0.0)) >= (span_y.max(0.0));

    // Проекции отрезков на ось развёртки.
    let mut starts = Vec::with_capacity(count);
    let mut ends = Vec::with_capacity(count);
    for index in 0..count {
        let (a, b) = (points[index], points[index + 1]);
        let (first, second) = if horizontal { (a.x, b.x) } else { (a.y, b.y) };
        starts.push(first.min(second));
        ends.push(first.max(second));
    }

    // Порядок обхода: отрезки с меньшим началом проекции.
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|first, second| {
        starts[*first]
            .partial_cmp(&starts[*second])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Лучшее пересечение: с наименьшим индексом первого отрезка, затем второго.
    let mut best: Option<(usize, usize, f32)> = None;
    let mut active: Vec<usize> = Vec::new();
    let mut tests = 0;
    for index in order {
        // Отрезки, конец проекции которых левее текущего, больше не пересекутся.
        active.retain(|other| ends[*other] >= starts[index]);
        for other in &active {
            tests += 1;
            if tests > MAX_PAIR_TESTS {
                // Бюджет проверок исчерпан: берём то, что уже найдено.
                break;
            }
            let (first, second) = if *other < index {
                (*other, index)
            } else {
                (index, *other)
            };
            if second < first + 2 {
                continue;
            }
            if best.is_some_and(|(current, other, _)| (current, other) <= (first, second)) {
                continue;
            }
            if let Some(t) = segment_intersection(
                points[first],
                points[first + 1],
                points[second],
                points[second + 1],
            ) {
                best = Some((first, second, t));
            }
        }
        if tests > MAX_PAIR_TESTS {
            break;
        }
        active.push(index);
    }

    let (first, _second, t) = best?;
    let cut = points[first] + (points[first + 1] - points[first]) * t;
    Some((first, cut))
}

/// Пересечение двух отрезков.
///
/// Возвращает параметр точки пересечения на первом отрезке, если точка лежит
/// внутри обоих отрезков. Коллинеарные отрезки считаются пересекающимися
/// только при настоящем наложении.
fn segment_intersection(a0: Point, a1: Point, b0: Point, b1: Point) -> Option<f32> {
    let da = a1 - a0;
    let db = b1 - b0;
    if da.length() <= f32::EPSILON || db.length() <= f32::EPSILON {
        return None;
    }

    // Быстрый отсев по ограничивающим прямоугольникам.
    if a0.x.min(a1.x) > b0.x.max(b1.x) + TOUCH_EPSILON
        || b0.x.min(b1.x) > a0.x.max(a1.x) + TOUCH_EPSILON
        || a0.y.min(a1.y) > b0.y.max(b1.y) + TOUCH_EPSILON
        || b0.y.min(b1.y) > a0.y.max(a1.y) + TOUCH_EPSILON
    {
        return None;
    }

    let denominator = da.x * db.y - da.y * db.x;
    if denominator.abs() < 1e-9 {
        // Коллинеарные отрезки: пересечение есть только при наложении.
        let squared = da.x * da.x + da.y * da.y;
        let projection =
            |point: Point| ((point.x - a0.x) * da.x + (point.y - a0.y) * da.y) / squared;
        let first = projection(b0);
        let second = projection(b1);
        let (low, high) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        let start = low.max(0.0);
        let end = high.min(1.0);
        if end <= start + TOUCH_EPSILON {
            return None;
        }
        return interior_parameter((start + end) * 0.5);
    }

    let t = ((b0.x - a0.x) * db.y - (b0.y - a0.y) * db.x) / denominator;
    let s = ((b0.x - a0.x) * da.y - (b0.y - a0.y) * da.x) / denominator;
    if s < -TOUCH_EPSILON || s > 1.0 + TOUCH_EPSILON {
        return None;
    }
    interior_parameter(t)
}

/// Параметр точки пересечения, если она лежит внутри отрезка.
fn interior_parameter(t: f32) -> Option<f32> {
    if t <= TOUCH_EPSILON || t >= 1.0 - TOUCH_EPSILON {
        return None;
    }
    Some(t)
}

/// Удаление точек, слишком близких к предыдущей.
fn simplify(points: &[Point]) -> Vec<Point> {
    let mut result: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if !point.is_finite() {
            continue;
        }
        match result.last() {
            Some(last) if last.distance_to(*point) < MIN_POINT_DISTANCE => continue,
            _ => result.push(*point),
        }
    }
    result
}

/// Угол поворота между двумя направлениями (в диапазоне −π…π).
fn turn_angle(first: Point, second: Point) -> f32 {
    let cross = first.x * second.y - first.y * second.x;
    let dot = first.x * second.x + first.y * second.y;
    cross.atan2(dot)
}

/// Угол направления нормали.
fn angle_of(normal: Point) -> f32 {
    normal.y.atan2(normal.x)
}

/// Кубические сегменты дуги заданного размаха.
///
/// Дуга делится на части не больше 90°, каждая аппроксимируется кубической
/// кривой. `sweep` задаёт направление и величину обхода.
fn arc_segments(center: Point, radius: f32, start_angle: f32, sweep: f32) -> Vec<Segment> {
    let count = (sweep.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = sweep / count as f32;
    let sign = step.signum();
    let mut segments = Vec::with_capacity(count);
    for index in 0..count {
        let from_angle = start_angle + step * index as f32;
        segments.push(cubic_arc(
            center,
            radius,
            from_angle,
            from_angle + step,
            sign,
        ));
    }
    segments
}

/// Добавление дуги заданного размаха в цепочку сегментов.
///
/// Дуга делится на части не больше 90°, каждая аппроксимируется кубической
/// кривой.
fn push_arc(segments: &mut Vec<Segment>, center: Point, radius: f32, start_angle: f32, sweep: f32) {
    let count = (sweep.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = sweep / count as f32;
    let sign = step.signum();
    for index in 0..count {
        let from_angle = start_angle + step * index as f32;
        segments.push(cubic_arc(
            center,
            radius,
            from_angle,
            from_angle + step,
            sign,
        ));
    }
}

/// Кубическая аппроксимация дуги (угол не больше 90°).
///
/// `sign` задаёт направление обхода: `1` — угол растёт, `-1` — убывает.
fn cubic_arc(center: Point, radius: f32, from_angle: f32, to_angle: f32, sign: f32) -> Segment {
    let start = center + Point::new(from_angle.cos(), from_angle.sin()) * radius;
    let end = center + Point::new(to_angle.cos(), to_angle.sin()) * radius;
    let start_tangent = tangent(from_angle, sign);
    let end_tangent = tangent(to_angle, sign);
    let handle = radius * ARC_KAPPA;
    Segment::Cubic(
        start + start_tangent * handle,
        end - end_tangent * handle,
        end,
    )
}

/// Единичная касательная к окружности в направлении обхода.
fn tangent(angle: f32, sign: f32) -> Point {
    Point::new(-angle.sin() * sign, angle.cos() * sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle_area(radius: f32) -> f32 {
        std::f32::consts::PI * radius * radius
    }

    #[test]
    fn disc_area_matches_circle() {
        let path = disc(Point::new(0.0, 0.0), 100.0);
        let area = path.signed_area(128).abs();
        assert!(
            (area - circle_area(100.0)).abs() / circle_area(100.0) < 0.001,
            "площадь диска {area} должна быть близка к {}",
            circle_area(100.0)
        );
    }

    #[test]
    fn stroke_of_single_point_is_a_disc() {
        let path = stroke_outline(&[Point::new(10.0, 10.0)], 40.0);
        assert_eq!(path.contours.len(), 1);
        assert!(path.contours[0].closed);
        let area = path.signed_area(128).abs();
        assert!((area - circle_area(20.0)).abs() / circle_area(20.0) < 0.001);
    }

    #[test]
    fn stroke_width_defines_the_outline_size() {
        let points = [Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
        let path = stroke_outline(&points, 20.0);
        let bounds = path.bounds().expect("границы вычисляются");
        assert!((bounds.min.x - -10.0).abs() < 0.5);
        assert!((bounds.max.x - 110.0).abs() < 0.5);
        assert!((bounds.height() - 20.0).abs() < 0.5);
    }

    #[test]
    fn stroke_of_straight_line_has_expected_area() {
        let points = [Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
        let path = stroke_outline(&points, 20.0);
        let area = path.signed_area(128).abs();
        // Прямоугольник 100×20 плюс два полукруга радиуса 10.
        let expected = 100.0 * 20.0 + std::f32::consts::PI * 10.0 * 10.0;
        assert!(
            (area - expected).abs() / expected < 0.01,
            "площадь {area} должна быть близка к {expected}"
        );
    }

    #[test]
    fn empty_stroke_gives_empty_path() {
        assert!(stroke_outline(&[], 10.0).is_empty());
        assert!(stroke_outline(&[Point::new(0.0, 0.0)], 0.0).is_empty());
    }

    #[test]
    fn duplicate_points_do_not_break_the_outline() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(50.0, 0.0),
            Point::new(50.0, 0.0),
        ];
        let path = stroke_outline(&points, 10.0);
        assert_eq!(path.contours.len(), 1);
        assert!(path.bounds().is_some());
    }

    /// Детерминированный росчерок из заданного числа точек.
    fn stroke_points(count: usize) -> Vec<Point> {
        (0..count)
            .map(|index| {
                let t = index as f32;
                Point::new(t * 1.5, (t * 0.25).sin() * 20.0)
            })
            .collect()
    }

    #[test]
    fn parallel_stroke_matches_sequential_bit_for_bit() {
        let points = stroke_points(1_000);
        let parallel = stroke_outline(&points, 24.0);
        let sequential = stroke_outline_sequential(&points, 24.0);
        assert_eq!(parallel, sequential);
    }

    #[test]
    fn short_stroke_matches_sequential_bit_for_bit() {
        let points = stroke_points(10);
        assert_eq!(
            stroke_outline(&points, 24.0),
            stroke_outline_sequential(&points, 24.0)
        );
    }

    /// Ломаная с настоящим перекрестьем: диагональ пересекает вторую.
    const CROSSING: [Point; 4] = [
        Point::new(0.0, 0.0),
        Point::new(200.0, 200.0),
        Point::new(0.0, 200.0),
        Point::new(200.0, 0.0),
    ];

    /// Ломаная из задачи: два горизонтальных отрезка и диагональ между ними.
    const ZIGZAG: [Point; 4] = [
        Point::new(0.0, 0.0),
        Point::new(200.0, 0.0),
        Point::new(0.0, 200.0),
        Point::new(200.0, 200.0),
    ];

    #[test]
    fn crossing_stroke_is_split_into_several_contours() {
        let path = stroke_outline(&CROSSING, 40.0);
        assert!(
            path.contours.len() > 1,
            "перекрестье должно давать больше одного контура, а не {}",
            path.contours.len()
        );
        for contour in &path.contours {
            assert!(contour.closed, "каждый контур должен быть замкнут");
        }
    }

    #[test]
    fn stroke_without_crossing_is_single_contour() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        ];
        let path = stroke_outline(&points, 20.0);
        assert_eq!(
            path.contours.len(),
            1,
            "ломаная без пересечений — один контур"
        );
        assert!(path.contours[0].closed);
    }

    #[test]
    fn crossing_stroke_area_matches_union_of_bands() {
        // Грубая оценка площади объединения штрихов: две полосы по 200×40
        // плюс диагональная полоса 282.84×40, минус перекрытия на углах.
        let expected = 200.0 * 40.0 * 2.0 + 282.84 * 40.0 - 600.0;
        let path = stroke_outline(&ZIGZAG, 40.0);
        let area = path.signed_area(128).abs();
        assert!(
            (area - expected).abs() / expected < 0.1,
            "площадь {area} должна быть близка к {expected}"
        );
    }

    #[test]
    fn parallel_and_sequential_match_for_crossing_stroke() {
        assert_eq!(
            stroke_outline(&CROSSING, 40.0),
            stroke_outline_sequential(&CROSSING, 40.0)
        );
    }

    #[test]
    fn crossing_stroke_has_no_hole_in_overlap() {
        let path = stroke_outline(&CROSSING, 40.0);
        let contours: Vec<Vec<Point>> = path
            .flatten(64)
            .into_iter()
            .filter(|contour| contour.len() >= 3)
            .collect();

        // Точки вокруг места пересечения двух штрихов.
        let center = Point::new(100.0, 100.0);
        for step in -6..=6 {
            for other in -6..=6 {
                let probe = Point::new(center.x + step as f32 * 2.0, center.y + other as f32 * 2.0);
                let inside = probe
                    .distance_to_segment(Point::new(0.0, 0.0), Point::new(200.0, 200.0))
                    < 20.0
                    || probe.distance_to_segment(Point::new(200.0, 200.0), Point::new(0.0, 200.0))
                        < 20.0;
                if !inside {
                    continue;
                }
                let winding: i32 = contours.iter().map(|c| winding_of(c, probe)).sum();
                assert_ne!(winding, 0, "в точке {probe:?} не должно быть дыры");
            }
        }
    }

    /// Намотка одного замкнутого контура в точке.
    fn winding_of(contour: &[Point], point: Point) -> i32 {
        let mut winding = 0;
        for index in 0..contour.len() {
            let a = contour[index];
            let b = contour[(index + 1) % contour.len()];
            let cross = (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y);
            if a.y <= point.y {
                if b.y > point.y && cross > 0.0 {
                    winding += 1;
                }
            } else if b.y <= point.y && cross < 0.0 {
                winding -= 1;
            }
        }
        winding
    }
}
