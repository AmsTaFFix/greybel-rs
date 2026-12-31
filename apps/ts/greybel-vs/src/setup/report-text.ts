import { JsonReader, JsonWriter } from '@typeport/typecast-json';

import { StatusReport } from '../doctor/greyhack-setup.generated';

/** A status report as the JSON text the extension posts to its pages, which receive no class instances. */
export class StatusReportText {
  static write(report: StatusReport): string {
    const writer = new JsonWriter();

    report.writeJson(writer);

    return writer.getText();
  }

  static read(text: string): StatusReport {
    return StatusReport.readJson(JsonReader.parse(text));
  }
}
