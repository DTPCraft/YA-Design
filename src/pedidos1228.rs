//! Checks of the requests of 28 December 2026 (`--selftest`): a chart's data in order of a
//! series' values (ascending and descending, every category's own settings along), and its data
//! taken from a CSV file's text.

use crate::chart::{Chart, ChartKind, Series};

/// The checks, each with what it saw.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    {
        let mut c = Chart::new(ChartKind::Column);
        c.categories = vec!["A".into(), "B".into(), "C".into()];
        c.series = vec![Series::new("Uno", &[3.0, 1.0, 2.0]), Series::new("Dos", &[30.0, 10.0, 20.0])];
        c.pulled = vec![true, false, false];
        c.sort_rows(0, true);
        let up = (c.categories.clone(), c.series[0].values.clone(), c.series[1].values.clone(), c.pulled.clone());
        c.sort_rows(0, false);
        let down = c.categories.clone();
        let ok_up = up.0 == ["B", "C", "A"] && up.1 == [Some(1.0), Some(2.0), Some(3.0)] && up.2 == [Some(10.0), Some(20.0), Some(30.0)] && up.3 == [false, false, true];
        let ok_down = down == ["A", "C", "B"];
        out.push((format!("gráfico: orden ascendente {:?} y descendente {:?}, con sus otras series y sus sectores separados", up.0, down), ok_up && ok_down));
    }
    {
        let mut c = Chart::new(ChartKind::Column);
        let text = crate::chartplus::csv_text("\u{feff}Mes;Ventas;Gastos\nEne;10;4\nFeb;20,5;6\n".as_bytes());
        let ok = c.from_table(&text);
        let read = (c.categories.clone(), c.series.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), c.series.first().map(|s| s.values.clone()).unwrap_or_default());
        let good = ok && read.0 == ["Ene", "Feb"] && read.1 == ["Ventas", "Gastos"] && read.2 == [Some(10.0), Some(20.5)];
        out.push((format!("gráfico: datos de un archivo CSV (con marca de inicio, punto y coma y coma decimal): {:?}", read), good));
    }
    out
}
